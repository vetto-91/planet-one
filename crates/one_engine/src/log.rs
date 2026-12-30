//! Logging strutturato (`tracing` + `tracing_subscriber`) e `LogPlugin`.

use crate::ecs::{App, Plugin};
pub use tracing::{Level, debug, error, info, info_span, trace, warn};
pub use tracing_subscriber;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

pub type BoxedFmtLayer = Box<dyn Layer<tracing_subscriber::Registry> + Send + Sync + 'static>;

#[derive(Clone)]
pub struct LogPlugin {
    pub level: Level,
    pub filter: String,
    pub fmt_layer: fn(&mut App) -> Option<BoxedFmtLayer>,
}

fn default_fmt_layer(_app: &mut App) -> Option<BoxedFmtLayer> {
    None
}

impl Default for LogPlugin {
    fn default() -> Self {
        Self {
            level: Level::INFO,
            filter: String::new(),
            fmt_layer: default_fmt_layer,
        }
    }
}

impl Plugin for LogPlugin {
    fn build(&self, app: &mut App) {
        static INIT: std::sync::Once = std::sync::Once::new();
        let custom = (self.fmt_layer)(app);
        let max_level = tracing_subscriber::filter::LevelFilter::from_level(self.level);
        INIT.call_once(move || {
            if let Some(layer) = custom {
                let _ = tracing_subscriber::registry()
                    .with(layer)
                    .with(max_level)
                    .try_init();
            } else {
                let _ = tracing_subscriber::registry()
                    .with(tracing_subscriber::fmt::layer())
                    .with(max_level)
                    .try_init();
            }
        });
    }
}
