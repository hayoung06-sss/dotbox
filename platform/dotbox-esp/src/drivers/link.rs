//! 모듈 간 ESP-NOW 무선 링크 드라이버 (`dotbox_core::hal::Link` 구현).
//! 콜백에서는 데이터를 고정 버퍼 큐로 복사만 하고, 상태 변경은 엔진 루프 스레드에서만 처리한다.

use std::sync::{Arc, Mutex};

use dotbox_core::hal::Link;
use dotbox_core::{Error, Result};
use esp_idf_hal::modem::Modem;
use esp_idf_svc::espnow::{BROADCAST, EspNow, PeerInfo, ReceiveInfo};
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::wifi::{ClientConfiguration, Configuration, EspWifi};

/// ESP-NOW 단일 패킷 최대 페이로드 크기(바이트).
pub const MAX_PACKET_BYTES: usize = 250;

/// 수신 링 버퍼 슬롯 수.
const RX_QUEUE_CAP: usize = 16;

struct RxSlot {
    data: [u8; MAX_PACKET_BYTES],
    len: usize,
}

impl Default for RxSlot {
    fn default() -> Self {
        Self {
            data: [0; MAX_PACKET_BYTES],
            len: 0,
        }
    }
}

/// 힙 할당 없이 콜백에서 엔진 루프로 패킷을 넘기는 고정 링 버퍼.
struct RxQueue {
    slots: [RxSlot; RX_QUEUE_CAP],
    head: usize,
    len: usize,
}

impl RxQueue {
    fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| RxSlot::default()),
            head: 0,
            len: 0,
        }
    }

    fn push(&mut self, payload: &[u8]) {
        if self.len >= RX_QUEUE_CAP {
            // 큐가 가득 차면 가장 오래된 패킷을 버리고 최신 상태를 유지한다.
            self.head = (self.head + 1) % RX_QUEUE_CAP;
            self.len -= 1;
        }
        let tail = (self.head + self.len) % RX_QUEUE_CAP;
        let copy_len = payload.len().min(MAX_PACKET_BYTES);
        self.slots[tail].data[..copy_len].copy_from_slice(&payload[..copy_len]);
        self.slots[tail].len = copy_len;
        self.len += 1;
    }

    fn pop(&mut self, out: &mut [u8]) -> Option<usize> {
        if self.len == 0 {
            return None;
        }
        let slot = &self.slots[self.head];
        let copy_len = slot.len.min(out.len());
        out[..copy_len].copy_from_slice(&slot.data[..copy_len]);
        self.head = (self.head + 1) % RX_QUEUE_CAP;
        self.len -= 1;
        Some(copy_len)
    }
}

/// ESP-NOW 기반 모듈 간 통신 드라이버.
pub struct EspLink {
    /// Wi-Fi 드라이버를 살려 두기 위해 소유한다.
    _wifi: EspWifi<'static>,
    espnow: EspNow<'static>,
    peer_mac: [u8; 6],
    tx_buf: [u8; MAX_PACKET_BYTES],
    tx_len: usize,
    rx_queue: Arc<Mutex<RxQueue>>,
}

impl EspLink {
    /// Wi-Fi(STA 모드)와 ESP-NOW를 초기화하고 브로드캐스트 피어를 등록한다.
    pub fn new(
        modem: Modem,
        sysloop: EspSystemEventLoop,
        nvs: EspDefaultNvsPartition,
    ) -> Result<Self> {
        let mut wifi = EspWifi::new(modem, sysloop, Some(nvs)).map_err(|_| Error::Io)?;
        wifi.set_configuration(&Configuration::Client(ClientConfiguration::default()))
            .map_err(|_| Error::Io)?;
        wifi.start().map_err(|_| Error::Io)?;

        let espnow = EspNow::take().map_err(|_| Error::Io)?;

        // 브로드캐스트 피어 등록 (초기 핸드셰이크 및 모듈 간 통신용)
        let mut broadcast_peer = PeerInfo::default();
        broadcast_peer.peer_addr = BROADCAST;
        broadcast_peer.channel = 0;
        broadcast_peer.ifidx = esp_idf_sys::wifi_interface_t_WIFI_IF_STA;
        broadcast_peer.encrypt = false;
        espnow.add_peer(broadcast_peer).map_err(|_| Error::Io)?;

        let rx_queue = Arc::new(Mutex::new(RxQueue::new()));
        let rx_for_cb = Arc::clone(&rx_queue);
        espnow
            .register_recv_cb(move |_info: &ReceiveInfo, data: &[u8]| {
                if let Ok(mut queue) = rx_for_cb.lock() {
                    queue.push(data);
                }
            })
            .map_err(|_| Error::Io)?;

        Ok(Self {
            _wifi: wifi,
            espnow,
            peer_mac: BROADCAST,
            tx_buf: [0; MAX_PACKET_BYTES],
            tx_len: 0,
            rx_queue,
        })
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
        self.espnow
            .send(self.peer_mac, &self.tx_buf[..len])
            .map_err(|_| Error::Io)
    }

    fn try_recv(&mut self, buf: &mut [u8]) -> Result<Option<usize>> {
        let mut queue = self.rx_queue.lock().map_err(|_| Error::Io)?;
        Ok(queue.pop(buf))
    }
}