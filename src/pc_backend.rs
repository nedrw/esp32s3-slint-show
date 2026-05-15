use slint::ComponentHandle;

use crate::app;

/// PC native backend: uses Slint's default platform (winit + femtovg GPU renderer).
pub fn run() {
    let app = app::create_app();
    app.run().unwrap();
}
