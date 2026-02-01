#[derive(defmt::Format, serde::Serialize, serde::Deserialize)]
pub struct Config {
    pub pre_weld_time_ms: u32,
    pub pre_weld_count: u32,
    pub weld_time_ms: u32,
    pub weld_count: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            pre_weld_time_ms: 50,
            pre_weld_count: 1,
            weld_time_ms: 100,
            weld_count: 1,
        }
    }
}
