//! Renders Yii 1 mail views outside the application: a PHP harness replaces Yii,
//! CHtml, ThemeStyle and the models with stubs that read a JSON fixture.

pub mod api;
pub mod drafts;
pub mod editing;
pub mod error;
pub mod fixture;
pub mod mcp;
pub mod render;
pub mod snapshot;
pub mod workspace;

pub use api::Session;
pub use error::{Error, Result};
pub use render::{Fix, FixTarget, Issue, RenderOutput, Renderer};
pub use snapshot::ExportedImage;
pub use workspace::{Settings, TemplateEntry, Workspace};
