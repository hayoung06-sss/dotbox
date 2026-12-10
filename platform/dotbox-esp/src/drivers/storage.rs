//! 플래시 NVS 및 역할 레코드 파티션 저장소 드라이버 (`dotbox_core::hal::Storage` 구현).

use dotbox_core::hal::Storage;
use dotbox_core::pairing::{ROLE_RECORD_LEN, RoleRecord};
use dotbox_core::{Error, Result};
use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs, NvsDefault};

/// ESP32 NVS 기반 비휘발성 키-값 저장소 드라이버.
pub struct EspStorage {
    namespace: &'static str,
    nvs: EspNvs<NvsDefault>,
}

impl EspStorage {
    /// 지정한 NVS 네임스페이스로 저장소 드라이버를 초기화한다.
    pub fn new(partition: EspDefaultNvsPartition, namespace: &'static str) -> Result<Self> {
        let nvs = EspNvs::new(partition, namespace, true).map_err(|_| Error::Io)?;
        Ok(Self { namespace, nvs })
    }

    /// 사용 중인 NVS 네임스페이스를 돌려준다.
    pub fn namespace(&self) -> &'static str {
        self.namespace
    }
}

impl Storage for EspStorage {
    fn read(&mut self, key: &str, buf: &mut [u8]) -> Result<Option<usize>> {
        match self.nvs.get_raw(key, buf).map_err(|_| Error::Io)? {
            Some(slice) => Ok(Some(slice.len())),
            None => Ok(None),
        }
    }

    fn write(&mut self, key: &str, data: &[u8]) -> Result<()> {
        self.nvs.set_raw(key, data).map_err(|_| Error::Io)
    }
}

/// 플래시의 `dotbox` 파티션(`0x10000`)에서 `dotbox flash --side`가 기록한 역할 레코드를 읽는다.
/// 파티션이 없거나 지워졌거나 CRC가 맞지 않으면 `None`을 돌려준다.
pub fn read_role_record() -> Option<RoleRecord> {
    let label = c"dotbox";
    let partition = unsafe {
        esp_idf_sys::esp_partition_find_first(
            esp_idf_sys::esp_partition_type_t_ESP_PARTITION_TYPE_DATA,
            0x40,
            label.as_ptr(),
        )
    };
    if partition.is_null() {
        return None;
    }

    let mut buf = [0u8; ROLE_RECORD_LEN];
    let err = unsafe {
        esp_idf_sys::esp_partition_read(partition, 0, buf.as_mut_ptr().cast(), ROLE_RECORD_LEN)
    };
    if err != esp_idf_sys::ESP_OK {
        return None;
    }
    RoleRecord::from_bytes(&buf).ok()
}