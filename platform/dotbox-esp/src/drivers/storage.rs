//! 플래시 NVS 및 역할 레코드 파티션 저장소 드라이버 (`dotbox_core::hal::Storage` 구현).

use dotbox_core::Result;
use dotbox_core::hal::Storage;

/// ESP32 NVS / 파티션 기반 비휘발성 저장소 드라이버.
pub struct EspStorage {
    namespace: &'static str,
}

impl EspStorage {
    /// 지정한 NVS 네임스페이스로 저장소 드라이버를 초기화한다.
    pub fn new(namespace: &'static str) -> Result<Self> {
        Ok(Self { namespace })
    }

    /// 사용 중인 NVS 네임스페이스를 돌려준다.
    pub fn namespace(&self) -> &'static str {
        self.namespace
    }
}

impl Storage for EspStorage {
    fn read(&mut self, _key: &str, _buf: &mut [u8]) -> Result<Option<usize>> {
        // TODO: esp-idf-svc EspNvs::get_raw로 _key 읽기 연결
        Ok(None)
    }

    fn write(&mut self, _key: &str, _data: &[u8]) -> Result<()> {
        // TODO: esp-idf-svc EspNvs::set_raw로 _key 쓰기 연결
        Ok(())
    }
}