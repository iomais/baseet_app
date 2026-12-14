// سهّل — طبقة المنطق والبيانات (مشتركة بين واجهة Slint القديمة وواجهة Tauri الجديدة)
pub mod accounts;
pub mod db;
pub mod import;
pub mod invoice;
pub mod ledger;
pub mod lists;
pub mod model;
pub mod paths;
pub mod recon;
pub mod settings;
pub mod slaughter;
pub mod store;
pub mod stock;
pub mod xlsx;
pub mod text;
pub mod treasury;
pub mod update;

pub mod prelude {
    pub use crate::accounts::*;
    pub use crate::db::*;
    pub use crate::import::*;
    pub use crate::invoice::*;
    pub use crate::ledger::*;
    pub use crate::lists::*;
    pub use crate::model::*;
    pub use crate::paths::*;
    pub use crate::recon::*;
    pub use crate::settings::*;
    pub use crate::slaughter::*;
    pub use crate::stock::*;
    pub use crate::text::*;
    pub use crate::treasury::*;
}
