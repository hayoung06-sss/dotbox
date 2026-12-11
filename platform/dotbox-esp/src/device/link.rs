//! ESP-NOW 링크. 지금은 브로드캐스트로 주고받고, 상대 구분은 엔진의 세션 ID가 한다.

use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use dotbox_core::hal::Link;
use dotbox_core::protocol::MAX_MESSAGE_LEN;
use dotbox_core::{Error, Result};
use esp_idf_svc::espnow::{BROADCAST, EspNow, PeerInfo, ReceiveInfo};
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::sys;
use esp_idf_svc::wifi::{ClientConfiguration, Configuration, WifiDriver};

use super::io;

/// 받은 메시지 큐 길이. 가득 차면 새 메시지를 버린다. 엔진은 매 틱 전체 상태를 보내므로 회복된다.
const RX_QUEUE_LEN: usize = 16;

type Packet = ([u8; MAX_MESSAGE_LEN], usize);

pub struct EspNowLink {
    espnow: EspNow<'static>,
    rx: Receiver<Packet>,
    /// ESP-NOW가 쓰는 Wi-Fi. 링크가 살아 있는 동안 유지한다.
    _wifi: WifiDriver<'static>,
}

impl EspNowLink {
    pub fn new(
        modem: Modem<'static>,
        sysloop: EspSystemEventLoop,
        nvs: EspDefaultNvsPartition,
    ) -> Result<Self> {
        let mut wifi = WifiDriver::new(modem, sysloop, Some(nvs)).map_err(io("Wi-Fi"))?;
        wifi.set_configuration(&Configuration::Client(ClientConfiguration::default()))
            .map_err(io("Wi-Fi 설정"))?;
        wifi.start().map_err(io("Wi-Fi 시작"))?;

        let espnow = EspNow::take().map_err(io("ESP-NOW"))?;
        let (tx, rx) = sync_channel::<Packet>(RX_QUEUE_LEN);
        // Wi-Fi 태스크에서 불린다. 복사해서 큐에 넣기만 한다(CLAUDE.md).
        espnow
            .register_recv_cb(move |_info: &ReceiveInfo, data: &[u8]| {
                if data.len() <= MAX_MESSAGE_LEN {
                    let mut packet = [0; MAX_MESSAGE_LEN];
                    packet[..data.len()].copy_from_slice(data);
                    let _ = tx.try_send((packet, data.len()));
                }
            })
            .map_err(io("ESP-NOW 수신 콜백"))?;

        let mut peer: PeerInfo = unsafe { core::mem::zeroed() };
        peer.peer_addr = BROADCAST;
        peer.channel = 0;
        peer.ifidx = sys::wifi_interface_t_WIFI_IF_STA;
        peer.encrypt = false;
        espnow
            .add_peer(peer)
            .map_err(io("ESP-NOW 브로드캐스트 피어"))?;

        Ok(Self {
            espnow,
            rx,
            _wifi: wifi,
        })
    }
}

impl Link for EspNowLink {
    fn send(&mut self, data: &[u8]) -> Result<()> {
        self.espnow.send(BROADCAST, data).map_err(|err| {
            if err.code() == sys::ESP_ERR_ESPNOW_NO_MEM as sys::esp_err_t {
                Error::QueueFull
            } else {
                Error::Io
            }
        })
    }

    fn try_recv(&mut self, buf: &mut [u8]) -> Result<Option<usize>> {
        match self.rx.try_recv() {
            Ok((packet, len)) => {
                let len = len.min(buf.len());
                buf[..len].copy_from_slice(&packet[..len]);
                Ok(Some(len))
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(Error::Disconnected),
        }
    }
}
