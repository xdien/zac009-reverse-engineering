use std::collections::VecDeque;
use std::time::Duration;

use zac009_transport::{
    ConnectionState, DeviceIdentity, MAX_MESSAGE_BYTES, Transport, TransportError,
};

struct MemoryTransport {
    identity: DeviceIdentity,
    state: ConnectionState,
    sent: Vec<Vec<u8>>,
    incoming: VecDeque<Vec<u8>>,
}

impl Transport for MemoryTransport {
    fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }

    fn state(&self) -> ConnectionState {
        self.state
    }

    fn send(&mut self, message: &[u8], _timeout: Duration) -> Result<(), TransportError> {
        if message.len() > MAX_MESSAGE_BYTES {
            return Err(TransportError::MessageTooLarge {
                length: message.len(),
                limit: MAX_MESSAGE_BYTES,
            });
        }
        self.sent.push(message.to_vec());
        Ok(())
    }

    fn receive(&mut self, _timeout: Duration) -> Result<Vec<u8>, TransportError> {
        self.incoming.pop_front().ok_or(TransportError::Timeout)
    }
}

#[test]
fn memory_transport_roundtrip_and_timeout() {
    let mut transport = MemoryTransport {
        identity: DeviceIdentity::unknown(),
        state: ConnectionState::ReadOnly,
        sent: Vec::new(),
        incoming: VecDeque::from([vec![0x51, 0x01]]),
    };
    assert_eq!(transport.state(), ConnectionState::ReadOnly);
    assert_eq!(transport.identity(), &DeviceIdentity::unknown());

    transport
        .send(&[0x77, 0x77], Duration::from_millis(1))
        .expect("send");
    assert_eq!(transport.sent, vec![vec![0x77, 0x77]]);
    assert_eq!(
        transport
            .receive(Duration::from_millis(1))
            .expect("receive"),
        vec![0x51, 0x01]
    );
    assert!(matches!(
        transport.receive(Duration::from_millis(1)),
        Err(TransportError::Timeout)
    ));

    let too_large = vec![0_u8; MAX_MESSAGE_BYTES + 1];
    assert!(matches!(
        transport.send(&too_large, Duration::from_millis(1)),
        Err(TransportError::MessageTooLarge { .. })
    ));
}
