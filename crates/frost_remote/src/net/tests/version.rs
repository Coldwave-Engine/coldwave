//! Two programs that speak two versions of the wire refuse each other in words
//! (`E0570`), whichever of them hosts: no waiting for an answer that cannot be read.

use std::net::UdpSocket;
use std::path::Path;
use std::time::Duration;

use crate::net::link::OPENING;
use crate::net::wire::{self, Message};
use crate::net::Net;
use crate::session::Session;

fn duel() -> Session {
    Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/game.toml")).unwrap()
}

#[test]
fn a_host_tells_a_joiner_of_another_version_so_in_that_version_s_bytes() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let game = duel();
    let host = Net::host(&game, "127.0.0.1:0", game.game.net).unwrap();
    let older = UdpSocket::bind("127.0.0.1:0").unwrap();
    older.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let mut hello =
        wire::write(0, 255, &Message::Hello { files: host.files, engine: "0.5.0".into(), token: 0 });
    hello[4] = 1;
    older.send_to(&hello, host.link.address().unwrap()).unwrap();
    // The host's reading thread answers while the host does nothing.
    let mut buffer = [0_u8; 2048];
    let (n, _) = older.recv_from(&mut buffer).expect("the host says nothing to another version");
    assert_eq!(
        (&buffer[..4], buffer[4], buffer[5]),
        (&b"VNET"[..], 1, 3),
        "a refusal, as version 1 reads it"
    );
    let said = String::from_utf8_lossy(&buffer[11..n]).into_owned();
    assert!(
        said.contains("E0570") && said.contains(&format!("{} here and 1 there", wire::VERSION)),
        "{said}"
    );
}

#[test]
fn a_joiner_answered_in_another_version_stops_with_the_refusal() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let newer = UdpSocket::bind("127.0.0.1:0").unwrap();
    newer.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let address = newer.local_addr().unwrap();
    let answering = std::thread::spawn(move || {
        let mut buffer = [0_u8; 2048];
        let (_, from) = newer.recv_from(&mut buffer).unwrap();
        // Whatever a later version answers with: its first bytes say which it is.
        newer.send_to(&[b'V', b'N', b'E', b'T', wire::VERSION + 1, 2, 0, 0, 0, 0, 0, 9, 9, 9], from).unwrap();
    });
    let game = duel();
    let refused = Net::join(&game, address, Duration::from_secs(30), game.game.net, 0).err().unwrap();
    answering.join().unwrap();
    assert_eq!(refused.code(), "E0570");
    let said = format!("{} here and {} there", wire::VERSION, wire::VERSION + 1);
    assert!(refused.to_string().contains(&said), "{refused}");
}
