#![allow(dead_code)]

use std::{
    io::{BufRead, BufReader, ErrorKind, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub struct Server {
    pub address: String,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<Vec<String>>>,
}

impl Server {
    pub fn start(reply: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        Self::start_io(move |request, stream| {
            let _ = stream.write_all(&reply(request));
        })
    }

    pub fn start_io(reply: impl Fn(&str, &mut TcpStream) + Send + 'static) -> Self {
        let listener = (4700..=4799)
            .find_map(|port| TcpListener::bind(("127.0.0.1", port)).ok())
            .expect("a disposable test port is available");
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let ended = stop.clone();
        let worker = thread::spawn(move || serve(listener, ended, reply));
        Self {
            address,
            stop,
            worker: Some(worker),
        }
    }

    pub fn finish(mut self) -> Vec<String> {
        self.stop.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.join().unwrap();
        }
    }
}

fn serve(
    listener: TcpListener,
    stop: Arc<AtomicBool>,
    reply: impl Fn(&str, &mut TcpStream),
) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut requests = Vec::new();
    while !stop.load(Ordering::Acquire) && Instant::now() < deadline {
        match listener.accept() {
            Ok((mut stream, _)) => {
                // Windows gives an accepted socket the listener's non-blocking mode, so a request
                // that arrives a moment after the connection would read as WouldBlock and be dropped.
                stream.set_nonblocking(false).unwrap();
                stream.set_nodelay(true).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                stream
                    .set_write_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                if let Some(request) = read_request(&mut stream) {
                    reply(&request, &mut stream);
                    requests.push(request);
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5))
            }
            Err(error) => panic!("test listener failed: {error}"),
        }
    }
    requests
}

fn read_request(stream: &mut TcpStream) -> Option<String> {
    let mut reader = BufReader::new(stream);
    let mut request = String::new();
    while request.len() <= 16 * 1024 {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        request.push_str(&line);
        if line == "\r\n" {
            return with_body(reader, request);
        }
    }
    None
}

/// The request with its body, when the head says how long it is: a test of a post reads what was sent.
fn with_body(mut reader: BufReader<&mut TcpStream>, mut request: String) -> Option<String> {
    let length = request
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length:")?
                .trim()
                .parse()
                .ok()
        })
        .unwrap_or(0usize);
    if length > 16 * 1024 {
        return None;
    }
    let mut body = vec![0u8; length];
    std::io::Read::read_exact(&mut reader, &mut body).ok()?;
    request.push_str(&String::from_utf8(body).ok()?);
    Some(request)
}

pub fn response(status: u16, body: &[u8]) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    [head.as_bytes(), body].concat()
}
