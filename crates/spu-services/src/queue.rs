//! Nonblocking transfers for the pair of single-worker SPURS queues.
//! Compute the next header on a private copy. The adapter publishes it only
//! after copying the payload, under the same lock as GETLLAR and PUTLLC.

const DEPTH: u32 = 100;
const MESSAGE_BYTES: u32 = 0x1080;
const POP: usize = 0;
const PUSH: usize = 4;
const READERS: usize = 0x20;
const WRITERS: usize = 0x30;

#[repr(C)]
pub struct QueueLine {
    bytes: [u8; 128],
}

impl QueueLine {
    fn word(&self, offset: usize) -> u32 {
        let b = &self.bytes[offset..];
        u32::from_be_bytes([b[0], b[1], b[2], b[3]])
    }

    fn write_word(&mut self, offset: usize, value: u32) {
        self.bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Transfer,
    Delegate,
    RetryLater,
    Invalid,
}

#[repr(C)]
pub struct Plan {
    status: Status,
    slot_address: u32,
    taskset: u32,
    task: u32,
}

impl Plan {
    fn skip(status: Status) -> Self {
        Self {
            status,
            slot_address: 0,
            taskset: 0,
            task: 0,
        }
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_plan_transfer(line: &mut QueueLine, push: bool, peek: bool) -> Plan {
    let direction = if push { 2 } else { 1 };
    if line.word(8) != MESSAGE_BYTES || line.word(12) != DEPTH || line.word(0x1c) != direction {
        return Plan::skip(Status::Delegate);
    }
    let buffer = line.word(0x14);
    if buffer == 0 || line.word(0x10) != 0 || buffer > u32::MAX - DEPTH * MESSAGE_BYTES {
        return Plan::skip(Status::Invalid);
    }

    let (cursor, waiters) = if push {
        (PUSH, READERS)
    } else {
        (POP, WRITERS)
    };
    // A DMA reservation complements just one cursor. The opposite end
    // can still use all previously committed slots, including a peeked reply.
    let index = line.word(cursor);
    let read = committed_index(line.word(POP));
    let write = committed_index(line.word(PUSH));
    let period = 2 * DEPTH;
    if read >= period || write >= period || index >= period {
        return Plan::skip(Status::RetryLater);
    }
    let used = (write + period - read) % period;
    if used > DEPTH || (push && used == DEPTH) || (!push && used == 0) {
        return Plan::skip(Status::RetryLater);
    }

    let mut plan = Plan {
        status: Status::Transfer,
        slot_address: buffer + (index % DEPTH) * MESSAGE_BYTES,
        taskset: 0,
        task: 0,
    };
    if peek {
        return plan;
    }
    if line.bytes[waiters] != 0 {
        // This title runs one SPU task per queue pair.
        if line.bytes[waiters] != 1 || line.word(0x70) != 0 || line.word(0x74) == 0 {
            return Plan::skip(Status::Invalid);
        }
        plan.taskset = line.word(0x74);
        plan.task = u32::from(line.bytes[waiters + 1]);
        line.bytes[waiters..waiters + 2].fill(0);
    }
    line.write_word(cursor, (index + 1) % period);
    plan
}

fn committed_index(cursor: u32) -> u32 {
    if (cursor as i32) < 0 { !cursor } else { cursor }
}

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;
