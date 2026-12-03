use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Point, Role, Size, TestAppContext, WindowBounds, WindowOptions, base::Root,
    px,
};
use pinora_studio::{FoundationShell, init_app};

#[test]
fn protocol_crate_is_linked_directly() {
    assert_eq!(pinora_protocol::PROTOCOL_VERSION, 2);
    assert_eq!(pinora_protocol::SYSTEM_COMMAND_ID, "SSI");
    assert_eq!(
        pinora_protocol::bluetooth_config::DEVICE_NAME,
        "Pinora Dev ESP32"
    );
    assert_eq!(pinora_protocol::framing::MAX_LINE_BYTES, 8192);
}

#[gpui_kit::test]
fn foundation_window_renders_and_toggles_theme(cx: &mut TestAppContext) {
    cx.update(init_app);

    let (handle, _shell) = cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: px(1024.0),
                height: px(700.0),
            },
        };
        let (window, view) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |_window, cx| cx.new(FoundationShell::new),
        )
        .expect("open headless test window");
        (window.downcast::<Root>().expect("Root wrapper"), view)
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("foundation-status");
        assert_eq!(status.role(), Some(Role::Status));
        assert_eq!(status.label(), Some("Light"));

        window.click("theme-toggle", cx);
        let status_after = window.find("foundation-status");
        assert_eq!(status_after.label(), Some("Dark"));
    })
    .expect("headless window assertions");
}
