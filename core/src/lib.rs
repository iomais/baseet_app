// سهّل — طبقة المنطق والبيانات (مشتركة بين واجهة Slint القديمة وواجهة Tauri الجديدة)
pub mod accounts;
pub mod auth;
pub mod backup;
pub mod db;
pub mod fontmetrics;
pub mod install;
pub mod invoice;
pub mod lists;
pub mod matching;
pub mod matching_db;
pub mod model;
pub mod paths;
pub mod recon;
pub mod render;
pub mod settings;
pub mod signing;
pub mod single;
pub mod store;
pub mod stock;
pub mod xlsx;
pub mod text;
pub mod treasury;
pub mod undo;
pub mod update;

pub mod prelude {
    pub use crate::accounts::*;
    pub use crate::db::*;
    pub use crate::invoice::*;
    pub use crate::lists::*;
    pub use crate::model::*;
    pub use crate::paths::*;
    pub use crate::recon::*;
    pub use crate::settings::*;
    pub use crate::stock::*;
    pub use crate::text::*;
    pub use crate::treasury::*;
    pub use crate::undo::*;
}
