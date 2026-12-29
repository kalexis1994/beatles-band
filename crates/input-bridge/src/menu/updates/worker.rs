//! The render and guest threads only enqueue work and poll completion.
use desktop_updates::Offer;
use std::sync::mpsc::{self, Receiver};

pub(super) enum Request {
    Check(bool),
    Download(String),
    Restart(String),
}
pub(super) enum ResultState {
    Checked(Option<Offer>),
    Exit,
    Failed,
}

#[cfg(windows)]
fn perform(request: Request) -> ResultState {
    use desktop_updates::service;
    let result = match request {
        Request::Check(manual) => service::check(manual).map(ResultState::Checked),
        Request::Download(version) => {
            service::download(&version).map(|offer| ResultState::Checked(Some(offer)))
        }
        Request::Restart(version) => service::handoff(&version).map(|()| ResultState::Exit),
    };
    result.unwrap_or_else(|error| {
        eprintln!("[updates] {error:#}");
        ResultState::Failed
    })
}

pub(super) fn start(request: Request) -> Option<Receiver<ResultState>> {
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .name("desktop-updates".into())
        .spawn(move || {
            #[cfg(windows)]
            let result = perform(request);
            #[cfg(not(windows))]
            let result = match request {
                Request::Check(_manual) => ResultState::Checked(None),
                Request::Download(_version) | Request::Restart(_version) => ResultState::Failed,
            };
            let _ = send.send(result);
        })
        .ok()?;
    Some(receive)
}
