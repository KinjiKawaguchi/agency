//! The port of a test node: taken once and held until the node is dropped, so that no test ever binds a number it does
//! not hold. A port that was let go between a node's stop and its start can be handed to a test that binds port 0, and
//! the node could not open it again.
//!
//! Two sockets share the number (`SO_REUSEPORT`, so the second may bind it): `reserve` is bound and never listens, which
//! keeps the number taken and makes a connection to it refused while no node is up, and the listeners are made on it
//! when a node serves.
use tokio::net::TcpSocket;

pub struct HeldPort {
    number: u16,
    /// Bound and never listening: it is held, not read.
    #[allow(dead_code)]
    reserve: TcpSocket,
}

fn socket() -> TcpSocket {
    let socket = TcpSocket::new_v4().unwrap();
    socket.set_reuseport(true).unwrap();
    socket
}

impl HeldPort {
    /// Takes a free number. A node that must be the same on every run is known by a URL of its own and reached at this
    /// number (`PeerRoutes`): no number is bound by its value, so two runs at once never share one.
    pub fn take() -> Self {
        let reserve = socket();
        reserve.bind(([127, 0, 0, 1], 0).into()).unwrap();
        let number = reserve.local_addr().unwrap().port();
        Self { number, reserve }
    }

    pub fn number(&self) -> u16 {
        self.number
    }

    /// A listener on the held number, to serve on while the node is up, or for a stand-in peer while it is down. Needs a
    /// running tokio runtime.
    pub fn listen(&self) -> std::net::TcpListener {
        let socket = socket();
        socket.bind(([127, 0, 0, 1], self.number).into()).unwrap();
        socket.listen(1024).unwrap().into_std().unwrap()
    }
}
