//! Flash NVS and role record partition storage driver.

use dotbox_core::hal::Storage;
use dotbox_core::pairing::{ROLE_RECORD_LEN, RoleRecord};
use dotbox_core::{Error, Result};
use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs, NvsDefault};

pub struct EspStorage {
    namespace: &'static str,
    nvs: EspNvs<NvsDefault>,
}

impl EspStorage {
    pub fn new(partition: EspDefaultNvsPartition, namespace: &'static str) -> Result<Self> {
        let nvs = EspNvs::new(partition, namespace, true).map_err(|_| Error::Io)?;
        Ok(Self { namespace, nvs })
    }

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
        self.nvs.set_raw(key, data).map(|_| ()).map_err(|_| Error::Io)
    }
}

pub fn read_role_record() -> Option<RoleRecord> {
    let label = c"dotbox";
    let partition = unsafe {
        esp_idf_sys::esp_partition_find_first(
            esp_idf_sys::esp_partition_type_t_ESP_PARTITION_TYPE_DATA,
            esp_idf_sys::esp_partition_subtype_t_ESP_PARTITION_SUBTYPE_ANY,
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