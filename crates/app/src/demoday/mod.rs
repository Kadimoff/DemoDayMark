//! F2 DemoDay (branch f2-demoday): the programme's DemoDay stage in the browser.
//! Coordinator pages under `/demoday`, judges at `/j/<code>`, `/jp/<code>` and
//! `/juror`, teams at `/t/<code>` and `/komanda`, projector screens at
//! `/o/<slug>/stage|timer|speaker|reveal`. Data comes from `/dd/api/*` and the
//! `/dd/ws` WebSocket (crates/server/src/demoday).

pub mod client;
pub mod i18n;
pub mod ui;
