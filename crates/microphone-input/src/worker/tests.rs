use super::*;

#[derive(Default)]
struct Fake {
    sources: Vec<(u64, u16)>,
    opens: Vec<u64>,
    denied: Option<u64>,
}

impl Driver for Fake {
    type Device = u64;
    type Stream = u64;
    fn enumerate(&mut self) -> Result<Vec<(Endpoint, u64)>, String> {
        Ok(self
            .sources
            .iter()
            .map(|&(key, channels)| {
                (
                    Endpoint {
                        id: EndpointId(key),
                        name: "USB microphone".into(),
                        channels,
                    },
                    key,
                )
            })
            .collect())
    }
    fn open(&mut self, id: u64, _: Arc<Meter>) -> Result<u64, String> {
        self.opens.push(id);
        if self.denied == Some(id) {
            Err("Access denied".into())
        } else {
            Ok(id)
        }
    }
    fn pump(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn check(_: &mut u64) -> Result<(), String> {
        Ok(())
    }
    fn interval(_: bool) -> Duration {
        SCAN
    }
}

#[test]
fn duplicate_labels_and_reordering_do_not_switch_or_reopen_streams() -> Result<(), String> {
    let mut driver = Fake {
        sources: vec![(1, 2), (2, 1)],
        ..Fake::default()
    };
    let now = Instant::now();
    let mut entries = Entries::new();
    discover(&mut driver, &mut entries, &Preview::Off, now)?;
    assert!(driver.opens.is_empty());
    assert_eq!(entries.len(), 2);
    let request = Preview::Selected(vec![EndpointId(2)]);
    discover(&mut driver, &mut entries, &request, now)?;
    driver.sources.reverse();
    assert!(!discover(&mut driver, &mut entries, &request, now)?);
    assert_eq!(driver.opens, [2]);
    driver.sources.remove(0);
    discover(&mut driver, &mut entries, &request, now)?;
    assert!(!entries.contains_key(&EndpointId(2)));
    driver.sources.push((2, 1));
    discover(&mut driver, &mut entries, &request, now)?;
    assert_eq!(driver.opens, [2, 2]);
    discover(&mut driver, &mut entries, &Preview::Off, now)?;
    assert!(
        entries
            .values()
            .all(|e| e.stream.is_none() && e.input.meter.is_none())
    );
    Ok(())
}

#[test]
fn inaccessible_device_retries_independently_and_rebuilds_changed_channels() -> Result<(), String> {
    let mut driver = Fake {
        sources: vec![(1, 2), (2, 1)],
        denied: Some(1),
        ..Fake::default()
    };
    let now = Instant::now();
    let mut entries = Entries::new();
    discover(&mut driver, &mut entries, &Preview::All, now)?;
    assert!(entries[&EndpointId(1)].input.error.is_some());
    assert_eq!(entries[&EndpointId(2)].stream, Some(2));
    driver.denied = None;
    discover(&mut driver, &mut entries, &Preview::All, now + SCAN)?;
    assert_eq!(driver.opens, [1, 2]);
    discover(&mut driver, &mut entries, &Preview::All, now + RETRY)?;
    assert_eq!(entries[&EndpointId(1)].stream, Some(1));
    driver.sources[0].1 = 1;
    discover(&mut driver, &mut entries, &Preview::All, now + RETRY)?;
    assert_eq!(driver.opens, [1, 2, 1, 1]);
    Ok(())
}
