//! 모듈 간 ESP-NOW 무선 링크 드라이버 (`dotbox_core::hal::Link` 구현).
//! 콜백에서는 데이터를 고정 버퍼 큐로 복사만 하고, 상태 변경은 엔진 루프 스레드에서만 처리한다.

use dotbox_core::Result;
use dotbox_core::hal::Link;

/// ESP-NOW 단일 패킷 최대 페이로드 크기(바이트).
pub const MAX_PACKET_BYTES: usize = 250;

/// ESP-NOW 기반 모듈 간 통신 드라이버.
pub struct EspLink {
    tx_buf: [u8; MAX_PACKET_BYTES],
    tx_len: usize,
    connected: bool,
}

impl EspLink {
    /// ESP-NOW 링크 드라이버를 초기화한다.
    pub fn new() -> Result<Self> {
        Ok(Self {
            tx_buf: [0; MAX_PACKET_BYTES],
            tx_len: 0,
            connected: false,
        })
    }

    /// 상대 모듈 연결 여부를 돌려준다.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// 마지막으로 복사된 송신 페이로드 슬라이스를 돌려준다.
    pub fn last_tx(&self) -> &[u8] {
        &self.tx_buf[..self.tx_len]
    }
}

impl Link for EspLink {
    fn send(&mut self, data: &[u8]) -> Result<()> {
        let len = data.len().min(MAX_PACKET_BYTES);
        self.tx_buf[..len].copy_from_slice(&data[..len]);
        self.tx_len = len;
        // TODO: esp-idf-svc EspNow::send로 &self.tx_buf[..len] 송신
        Ok(())
    }

    fn try_recv(&mut self, _buf: &mut [u8]) -> Result<Option<usize>> {
        // TODO: ESP-NOW 수신 콜백이 채운 고정 큐에서 패킷 하나를 꺼내 _buf에 복사
        Ok(None)
    }
}