//! Demand-created JPEG encoding workers. Each worker owns a single request
//! and response slot. The source is an immutable shared RGB canvas, never a
//! copied image or a borrowed slice whose lifetime outlives its owner.
use super::{MAX_WORKERS, encode_dimensions};
use crate::desktop::decoder::worker_budget::Permit;
use anyhow::{Context, Result, ensure};
use std::{
    ops::Range,
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
};

struct Job {
    source: Arc<Vec<u8>>,
    range: Range<usize>,
    width: u16,
    height: u16,
    quality: u8,
    output: Vec<u8>,
}
type Completion = (Vec<u8>, Result<()>);

struct Worker {
    request: Option<SyncSender<Job>>,
    response: Receiver<Completion>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn new() -> Result<Self> {
        let (request, requests) = mpsc::sync_channel::<Job>(1);
        let (responses, response) = mpsc::sync_channel::<Completion>(1);
        let thread = thread::Builder::new()
            .name("intralink-jpeg-encode".into())
            .spawn(move || {
                while let Ok(job) = requests.recv() {
                    let Job {
                        source,
                        range,
                        width,
                        height,
                        quality,
                        mut output,
                    } = job;
                    let result = source
                        .get(range)
                        .context("Invalid shared JPEG strip")
                        .and_then(|rgb| {
                            encode_dimensions(width, height, quality, rgb, &mut output)
                        });
                    // A completion must prove that the worker no longer
                    // retains the RGB canvas. It can now be reused safely.
                    drop(source);
                    if responses.send((output, result)).is_err() {
                        break;
                    }
                }
            })
            .context("Start persistent JPEG worker")?;
        Ok(Self {
            request: Some(request),
            response,
            thread: Some(thread),
        })
    }

    fn submit(&self, job: Job) -> Result<()> {
        self.request
            .as_ref()
            .context("JPEG worker stopped")?
            .send(job)
            .map_err(|_| anyhow::anyhow!("JPEG worker disconnected"))
    }

    fn complete(&self) -> Result<Completion> {
        self.response
            .recv()
            .context("JPEG worker completion disconnected")
    }
}

pub(super) struct Pool {
    workers: Vec<Worker>,
    // Dropped only after the worker handles are joined.
    _permit: Permit,
}

impl Pool {
    pub(super) fn create(count: usize) -> Result<Option<Self>> {
        ensure!(
            (1..MAX_WORKERS).contains(&count),
            "Invalid JPEG worker reservation"
        );
        let Some(permit) = Permit::acquire(count) else {
            return Ok(None);
        };
        let mut pool = Self {
            workers: Vec::with_capacity(count),
            _permit: permit,
        };
        for _ in 0..count {
            pool.workers.push(Worker::new()?);
        }
        Ok(Some(pool))
    }

    pub(super) fn count(&self) -> usize {
        self.workers.len()
    }

    #[cfg(test)]
    pub(super) fn thread_ids(&self) -> Vec<thread::ThreadId> {
        self.workers
            .iter()
            .filter_map(|worker| worker.thread.as_ref().map(|handle| handle.thread().id()))
            .collect()
    }

    /// A single synchronous batch; no subsequent frame may enter until all
    /// dispatched jobs have completed. The caller encodes the first strip.
    pub(super) fn encode(
        &self,
        source: &Arc<Vec<u8>>,
        width: usize,
        strip_height: usize,
        quality: u8,
        output: &mut [Vec<u8>],
    ) -> Result<()> {
        let stride = width * 3;
        let strip_bytes = strip_height * stride;
        ensure!(
            output.len() == self.count() + 1 && source.len().div_ceil(strip_bytes) == output.len(),
            "Persistent JPEG strip count mismatch"
        );
        let mut dispatched = 0;
        let mut result = Ok(());
        for (index, (worker, buffer)) in self.workers.iter().zip(&mut output[1..]).enumerate() {
            let start = (index + 1) * strip_bytes;
            let end = (start + strip_bytes).min(source.len());
            let job = Job {
                source: Arc::clone(source),
                range: start..end,
                width: width as u16,
                height: ((end - start) / stride) as u16,
                quality,
                output: std::mem::take(buffer),
            };
            if let Err(error) = worker.submit(job) {
                result = Err(error);
                break;
            }
            dispatched += 1;
        }
        if result.is_ok() {
            let first = &source[..strip_bytes.min(source.len())];
            result = encode_dimensions(
                width as u16,
                (first.len() / stride) as u16,
                quality,
                first,
                &mut output[0],
            );
        }
        // Drain every successfully submitted job, including after an error
        // in the first strip or a different worker. Never publish partial data.
        for (worker, buffer) in self.workers[..dispatched].iter().zip(&mut output[1..]) {
            let received = match worker.complete() {
                Ok((bytes, status)) => {
                    *buffer = bytes;
                    status
                }
                Err(error) => Err(error),
            };
            if result.is_ok() {
                result = received;
            }
        }
        result
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // Disconnect all input and output channels before joining. In a
        // panic/unwind path a worker may still be sending its result; dropping
        // the response receiver prevents waiting on an unread bounded slot.
        for worker in self.workers.drain(..) {
            let Worker {
                request,
                response,
                thread,
            } = worker;
            drop(request);
            drop(response);
            if let Some(thread) = thread
                && thread.join().is_err()
            {
                eprintln!("Persistent JPEG worker stopped after panic");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_batch_drains_all_workers_before_canvas_reuse() -> Result<()> {
        let Some(pool) = Pool::create(1)? else {
            return Ok(());
        };
        let mut source = Arc::new(vec![31; 16 * 16 * 3]);
        let mut output = [Vec::new(), Vec::new()];
        assert!(pool.encode(&source, 16, 8, 0, &mut output).is_err());
        assert_eq!(Arc::strong_count(&source), 1);
        Arc::get_mut(&mut source)
            .context("Failed batch retained input")?
            .fill(127);
        pool.encode(&source, 16, 8, 75, &mut output)?;
        assert_eq!(Arc::strong_count(&source), 1);
        assert_eq!(output[0], output[1]);
        drop(pool);
        Ok(())
    }
}
