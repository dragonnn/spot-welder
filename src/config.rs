use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use embassy_sync::signal::Signal;

static CONFIG: Mutex<CriticalSectionRawMutex, Config> = Mutex::new(Config::new());
static CONFIG_CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

#[derive(defmt::Format, serde::Serialize, serde::Deserialize, Clone)]
pub struct Config {
    pub pre_weld_time_ms: u32,
    pub pre_weld_count: u32,
    pub weld_time_ms: u32,
    pub weld_count: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}

impl Config {
    pub const fn new() -> Self {
        Self {
            pre_weld_time_ms: 50,
            pre_weld_count: 1,
            weld_time_ms: 100,
            weld_count: 1,
        }
    }
}

pub async fn get_config() -> Config {
    CONFIG.lock().await.clone()
}

pub async fn wait_for_config_change() {
    CONFIG_CHANGED.wait().await;
}

pub fn was_config_changed() -> bool {
    CONFIG_CHANGED.signaled()
}

pub async fn set_config(new_config: Config) {
    let mut config = CONFIG.lock().await;
    *config = new_config;
    CONFIG_CHANGED.signal(());
}
