//! Convert a serialized event to an event trigger

use crate::{
    element::DesktopElement,
    file_upload::{DesktopFileDragEvent, DesktopFormData},
};
use dioxus_html::*;

pub(crate) struct SerializedHtmlEventConverter;

/// Downcast the platform event data, falling back to a default event when the
/// payload does not match the expected type.
#[cfg(target_env = "ohos")]
fn convert_or_fallback<T, D>(event: &PlatformEventData, fallback: impl FnOnce() -> D) -> D
where
    T: Clone + 'static,
    D: From<T>,
{
    match event.downcast::<T>().cloned() {
        Some(data) => data.into(),
        None => {
            tracing::warn!("failed to downcast event data; using default event");
            fallback()
        }
    }
}

#[cfg(not(target_env = "ohos"))]
impl HtmlEventConverter for SerializedHtmlEventConverter {
    /// This impl is special because it relies on the renderer to convert from serialized data to native data
    /// as an intermediate step.
    fn convert_drag_data(&self, event: &PlatformEventData) -> DragData {
        event
            .downcast::<DesktopFileDragEvent>()
            .cloned()
            .unwrap()
            .into()
    }

    /// This impl is special because it relies on the renderer to convert from serialized data to native data
    /// as an intermediate step.
    fn convert_form_data(&self, event: &PlatformEventData) -> FormData {
        event.downcast::<DesktopFormData>().cloned().unwrap().into()
    }

    /// This impl is special because it leverages the `DesktopElement` ref between the virtualdom and webview
    fn convert_mounted_data(&self, event: &PlatformEventData) -> MountedData {
        event.downcast::<DesktopElement>().cloned().unwrap().into()
    }

    fn convert_animation_data(&self, event: &PlatformEventData) -> AnimationData {
        event
            .downcast::<SerializedAnimationData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_cancel_data(&self, event: &PlatformEventData) -> CancelData {
        event
            .downcast::<SerializedCancelData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_clipboard_data(&self, event: &PlatformEventData) -> ClipboardData {
        event
            .downcast::<SerializedClipboardData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_composition_data(&self, event: &PlatformEventData) -> CompositionData {
        event
            .downcast::<SerializedCompositionData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_focus_data(&self, event: &PlatformEventData) -> FocusData {
        event
            .downcast::<SerializedFocusData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_image_data(&self, event: &PlatformEventData) -> ImageData {
        event
            .downcast::<SerializedImageData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_keyboard_data(&self, event: &PlatformEventData) -> KeyboardData {
        event
            .downcast::<SerializedKeyboardData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_media_data(&self, event: &PlatformEventData) -> MediaData {
        event
            .downcast::<SerializedMediaData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_mouse_data(&self, event: &PlatformEventData) -> MouseData {
        event
            .downcast::<SerializedMouseData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_pointer_data(&self, event: &PlatformEventData) -> PointerData {
        event
            .downcast::<SerializedPointerData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_resize_data(&self, event: &PlatformEventData) -> ResizeData {
        event
            .downcast::<SerializedResizeData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_scroll_data(&self, event: &PlatformEventData) -> ScrollData {
        event
            .downcast::<SerializedScrollData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_selection_data(&self, event: &PlatformEventData) -> SelectionData {
        event
            .downcast::<SerializedSelectionData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_toggle_data(&self, event: &PlatformEventData) -> ToggleData {
        event
            .downcast::<SerializedToggleData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_touch_data(&self, event: &PlatformEventData) -> TouchData {
        event
            .downcast::<SerializedTouchData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_transition_data(&self, event: &PlatformEventData) -> TransitionData {
        event
            .downcast::<SerializedTransitionData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_visible_data(&self, event: &PlatformEventData) -> VisibleData {
        event
            .downcast::<SerializedVisibleData>()
            .cloned()
            .unwrap()
            .into()
    }

    fn convert_wheel_data(&self, event: &PlatformEventData) -> WheelData {
        event
            .downcast::<SerializedWheelData>()
            .cloned()
            .unwrap()
            .into()
    }
}

#[cfg(target_env = "ohos")]
impl HtmlEventConverter for SerializedHtmlEventConverter {
    /// This impl is special because it relies on the renderer to convert from serialized data to native data
    /// as an intermediate step.
    fn convert_drag_data(&self, event: &PlatformEventData) -> DragData {
        convert_or_fallback::<DesktopFileDragEvent, _>(event, || fallback::FallbackEventData.into())
    }

    /// This impl is special because it relies on the renderer to convert from serialized data to native data
    /// as an intermediate step.
    fn convert_form_data(&self, event: &PlatformEventData) -> FormData {
        convert_or_fallback::<DesktopFormData, _>(event, || DesktopFormData::new(Vec::new()).into())
    }

    /// This impl is special because it leverages the `DesktopElement` ref between the virtualdom and webview
    fn convert_mounted_data(&self, event: &PlatformEventData) -> MountedData {
        convert_or_fallback::<DesktopElement, _>(event, || MountedData::new(()))
    }

    fn convert_animation_data(&self, event: &PlatformEventData) -> AnimationData {
        convert_or_fallback::<SerializedAnimationData, _>(event, || {
            fallback::FallbackEventData.into()
        })
    }

    fn convert_cancel_data(&self, event: &PlatformEventData) -> CancelData {
        convert_or_fallback::<SerializedCancelData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_clipboard_data(&self, event: &PlatformEventData) -> ClipboardData {
        convert_or_fallback::<SerializedClipboardData, _>(event, || {
            fallback::FallbackEventData.into()
        })
    }

    fn convert_composition_data(&self, event: &PlatformEventData) -> CompositionData {
        convert_or_fallback::<SerializedCompositionData, _>(event, || {
            fallback::FallbackEventData.into()
        })
    }

    fn convert_focus_data(&self, event: &PlatformEventData) -> FocusData {
        convert_or_fallback::<SerializedFocusData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_image_data(&self, event: &PlatformEventData) -> ImageData {
        convert_or_fallback::<SerializedImageData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_keyboard_data(&self, event: &PlatformEventData) -> KeyboardData {
        convert_or_fallback::<SerializedKeyboardData, _>(event, || {
            fallback::FallbackEventData.into()
        })
    }

    fn convert_media_data(&self, event: &PlatformEventData) -> MediaData {
        convert_or_fallback::<SerializedMediaData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_mouse_data(&self, event: &PlatformEventData) -> MouseData {
        convert_or_fallback::<SerializedMouseData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_pointer_data(&self, event: &PlatformEventData) -> PointerData {
        convert_or_fallback::<SerializedPointerData, _>(event, || {
            fallback::FallbackEventData.into()
        })
    }

    fn convert_resize_data(&self, event: &PlatformEventData) -> ResizeData {
        convert_or_fallback::<SerializedResizeData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_scroll_data(&self, event: &PlatformEventData) -> ScrollData {
        convert_or_fallback::<SerializedScrollData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_selection_data(&self, event: &PlatformEventData) -> SelectionData {
        convert_or_fallback::<SerializedSelectionData, _>(event, || {
            fallback::FallbackEventData.into()
        })
    }

    fn convert_toggle_data(&self, event: &PlatformEventData) -> ToggleData {
        convert_or_fallback::<SerializedToggleData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_touch_data(&self, event: &PlatformEventData) -> TouchData {
        convert_or_fallback::<SerializedTouchData, _>(event, || fallback::FallbackEventData.into())
    }

    fn convert_transition_data(&self, event: &PlatformEventData) -> TransitionData {
        convert_or_fallback::<SerializedTransitionData, _>(event, || {
            fallback::FallbackEventData.into()
        })
    }

    fn convert_visible_data(&self, event: &PlatformEventData) -> VisibleData {
        convert_or_fallback::<SerializedVisibleData, _>(event, || {
            fallback::FallbackEventData.into()
        })
    }

    fn convert_wheel_data(&self, event: &PlatformEventData) -> WheelData {
        convert_or_fallback::<SerializedWheelData, _>(event, || fallback::FallbackEventData.into())
    }
}

/// Zero-valued fallback event data used when downcasting a platform event fails.
#[cfg(any(target_env = "ohos", test))]
mod fallback {
    use super::*;
    use dioxus_html::geometry::{
        ClientPoint, ElementPoint, PagePoint, PixelsVector3D, ScreenPoint, WheelDelta,
    };
    use dioxus_html::input_data::{MouseButton, MouseButtonSet};

    pub(super) struct FallbackEventData;

    impl InteractionLocation for FallbackEventData {
        fn client_coordinates(&self) -> ClientPoint {
            ClientPoint::new(0.0, 0.0)
        }

        fn screen_coordinates(&self) -> ScreenPoint {
            ScreenPoint::new(0.0, 0.0)
        }

        fn page_coordinates(&self) -> PagePoint {
            PagePoint::new(0.0, 0.0)
        }
    }

    impl InteractionElementOffset for FallbackEventData {
        fn element_coordinates(&self) -> ElementPoint {
            ElementPoint::new(0.0, 0.0)
        }
    }

    impl ModifiersInteraction for FallbackEventData {
        fn modifiers(&self) -> Modifiers {
            Modifiers::default()
        }
    }

    impl PointerInteraction for FallbackEventData {
        fn trigger_button(&self) -> Option<MouseButton> {
            None
        }

        fn held_buttons(&self) -> MouseButtonSet {
            MouseButtonSet::empty()
        }
    }

    impl HasPointerData for FallbackEventData {
        fn pointer_id(&self) -> i32 {
            0
        }

        fn width(&self) -> f64 {
            0.0
        }

        fn height(&self) -> f64 {
            0.0
        }

        fn pressure(&self) -> f32 {
            0.0
        }

        fn tangential_pressure(&self) -> f32 {
            0.0
        }

        fn tilt_x(&self) -> i32 {
            0
        }

        fn tilt_y(&self) -> i32 {
            0
        }

        fn twist(&self) -> i32 {
            0
        }

        fn pointer_type(&self) -> String {
            String::new()
        }

        fn is_primary(&self) -> bool {
            false
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasMouseData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasFileData for FallbackEventData {
        fn files(&self) -> Vec<FileData> {
            Vec::new()
        }
    }

    impl HasDataTransferData for FallbackEventData {
        fn data_transfer(&self) -> DataTransfer {
            DataTransfer::new(SerializedDataTransfer {
                items: vec![],
                files: vec![],
                effect_allowed: "all".into(),
                drop_effect: "none".into(),
            })
        }
    }

    impl HasDragData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasWheelData for FallbackEventData {
        fn delta(&self) -> WheelDelta {
            WheelDelta::Pixels(PixelsVector3D::new(0.0, 0.0, 0.0))
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasKeyboardData for FallbackEventData {
        fn key(&self) -> Key {
            Key::Unidentified
        }

        fn code(&self) -> Code {
            Code::Unidentified
        }

        fn location(&self) -> Location {
            Location::Standard
        }

        fn is_auto_repeating(&self) -> bool {
            false
        }

        fn is_composing(&self) -> bool {
            false
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasTouchData for FallbackEventData {
        fn touches(&self) -> Vec<TouchPoint> {
            Vec::new()
        }

        fn touches_changed(&self) -> Vec<TouchPoint> {
            Vec::new()
        }

        fn target_touches(&self) -> Vec<TouchPoint> {
            Vec::new()
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasScrollData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn scroll_top(&self) -> f64 {
            0.0
        }

        fn scroll_left(&self) -> f64 {
            0.0
        }

        fn scroll_width(&self) -> i32 {
            0
        }

        fn scroll_height(&self) -> i32 {
            0
        }

        fn client_width(&self) -> i32 {
            0
        }

        fn client_height(&self) -> i32 {
            0
        }
    }

    impl HasAnimationData for FallbackEventData {
        fn animation_name(&self) -> String {
            String::new()
        }

        fn pseudo_element(&self) -> String {
            String::new()
        }

        fn elapsed_time(&self) -> f32 {
            0.0
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasTransitionData for FallbackEventData {
        fn property_name(&self) -> String {
            String::new()
        }

        fn pseudo_element(&self) -> String {
            String::new()
        }

        fn elapsed_time(&self) -> f32 {
            0.0
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasCompositionData for FallbackEventData {
        fn data(&self) -> String {
            String::new()
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasImageData for FallbackEventData {
        fn load_error(&self) -> bool {
            false
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasFormData for FallbackEventData {
        fn value(&self) -> String {
            String::new()
        }

        fn valid(&self) -> bool {
            false
        }

        fn values(&self) -> Vec<(String, FormValue)> {
            Vec::new()
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasResizeData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasVisibleData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasCancelData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasClipboardData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasFocusData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasMediaData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasSelectionData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    impl HasToggleData for FallbackEventData {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus_html::geometry::{ClientPoint, Coordinates, ElementPoint, PagePoint, ScreenPoint};
    #[cfg(target_env = "ohos")]
    use dioxus_html::geometry::{PixelsVector3D, WheelDelta};
    use dioxus_html::input_data::{MouseButton, MouseButtonSet};

    fn mismatched_event() -> PlatformEventData {
        PlatformEventData::new(Box::new(0u8))
    }

    /// UT for all `SerializedHtmlEventConverter` methods with mismatched event data.
    /// # Brief: every OHOS converter returns its zero-valued default instead of panicking.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_all_converters_fallback_on_mismatched_event() {
        let converter = SerializedHtmlEventConverter;
        let event = mismatched_event();

        let drag = converter.convert_drag_data(&event);
        assert_eq!(drag.client_coordinates(), ClientPoint::new(0.0, 0.0));
        assert_eq!(drag.modifiers(), Modifiers::default());
        assert_eq!(drag.trigger_button(), None);
        assert!(drag.held_buttons().is_empty());
        assert!(drag.files().is_empty());
        assert!(drag.data_transfer().files().is_empty());

        let form = converter.convert_form_data(&event);
        assert_eq!(form.value(), "");
        assert!(!form.valid());
        assert!(form.values().is_empty());
        assert!(form.files().is_empty());

        let _mounted = converter.convert_mounted_data(&event);

        let animation = converter.convert_animation_data(&event);
        assert_eq!(animation.animation_name(), "");
        assert_eq!(animation.pseudo_element(), "");
        assert_eq!(animation.elapsed_time(), 0.0);

        let _cancel = converter.convert_cancel_data(&event);
        let _clipboard = converter.convert_clipboard_data(&event);

        let composition = converter.convert_composition_data(&event);
        assert_eq!(composition.data(), "");

        let _focus = converter.convert_focus_data(&event);

        let image = converter.convert_image_data(&event);
        assert!(!image.load_error());

        let keyboard = converter.convert_keyboard_data(&event);
        assert_eq!(keyboard.key(), Key::Unidentified);
        assert_eq!(keyboard.code(), Code::Unidentified);
        assert_eq!(keyboard.location(), Location::Standard);
        assert!(!keyboard.is_auto_repeating());
        assert!(!keyboard.is_composing());
        assert_eq!(keyboard.modifiers(), Modifiers::default());

        let _media = converter.convert_media_data(&event);

        let mouse = converter.convert_mouse_data(&event);
        assert_eq!(mouse.client_coordinates(), ClientPoint::new(0.0, 0.0));
        assert_eq!(mouse.screen_coordinates(), ScreenPoint::new(0.0, 0.0));
        assert_eq!(mouse.page_coordinates(), PagePoint::new(0.0, 0.0));
        assert_eq!(mouse.element_coordinates(), ElementPoint::new(0.0, 0.0));
        assert_eq!(mouse.modifiers(), Modifiers::default());
        assert_eq!(mouse.trigger_button(), None);
        assert!(mouse.held_buttons().is_empty());

        let pointer = converter.convert_pointer_data(&event);
        assert_eq!(pointer.pointer_id(), 0);
        assert_eq!(pointer.width(), 0.0);
        assert_eq!(pointer.height(), 0.0);
        assert_eq!(pointer.pressure(), 0.0);
        assert_eq!(pointer.tangential_pressure(), 0.0);
        assert_eq!(pointer.tilt_x(), 0);
        assert_eq!(pointer.tilt_y(), 0);
        assert_eq!(pointer.twist(), 0);
        assert_eq!(pointer.pointer_type(), "");
        assert!(!pointer.is_primary());

        let _resize = converter.convert_resize_data(&event);

        let scroll = converter.convert_scroll_data(&event);
        assert_eq!(scroll.scroll_top(), 0.0);
        assert_eq!(scroll.scroll_left(), 0.0);
        assert_eq!(scroll.scroll_width(), 0);
        assert_eq!(scroll.scroll_height(), 0);
        assert_eq!(scroll.client_width(), 0);
        assert_eq!(scroll.client_height(), 0);

        let _selection = converter.convert_selection_data(&event);
        let _toggle = converter.convert_toggle_data(&event);

        let touch = converter.convert_touch_data(&event);
        assert!(touch.touches().is_empty());
        assert!(touch.touches_changed().is_empty());
        assert!(touch.target_touches().is_empty());

        let transition = converter.convert_transition_data(&event);
        let debug = format!("{transition:?}");
        assert!(debug.contains("property_name: \"\""), "unexpected: {debug}");
        assert!(
            debug.contains("pseudo_element: \"\""),
            "unexpected: {debug}"
        );
        assert!(debug.contains("elapsed_time: 0.0"), "unexpected: {debug}");

        let _visible = converter.convert_visible_data(&event);

        let wheel = converter.convert_wheel_data(&event);
        assert_eq!(
            wheel.delta(),
            WheelDelta::Pixels(PixelsVector3D::new(0.0, 0.0, 0.0))
        );
    }

    /// UT for upstream converter panic behavior on non-OHOS with mismatched data.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    #[should_panic]
    fn ut_mismatched_event_panics_like_upstream() {
        let converter = SerializedHtmlEventConverter;
        let event = mismatched_event();
        let _ = converter.convert_mouse_data(&event);
    }

    /// UT for fallback event data trait methods not reached through wrappers.
    /// # Brief: every fallback `as_any` returns the fallback value and form defaults stay empty and invalid.
    #[test]
    fn ut_fallback_event_data_downcast_and_form_defaults() {
        let fb = fallback::FallbackEventData;
        assert!(HasPointerData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasMouseData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasDragData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasWheelData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasKeyboardData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasTouchData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasScrollData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasAnimationData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasTransitionData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasCompositionData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasImageData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasFormData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasResizeData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasVisibleData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasCancelData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasClipboardData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasFocusData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasMediaData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasSelectionData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert!(HasToggleData::as_any(&fb).is::<fallback::FallbackEventData>());
        assert_eq!(HasFormData::value(&fb), "");
        assert!(!HasFormData::valid(&fb));
        assert!(HasFormData::values(&fb).is_empty());
    }

    fn sample_coordinates() -> Coordinates {
        Coordinates::new(
            ScreenPoint::new(1.0, 2.0),
            ClientPoint::new(3.0, 4.0),
            ElementPoint::new(5.0, 6.0),
            PagePoint::new(7.0, 8.0),
        )
    }

    /// UT for `SerializedHtmlEventConverter` with matching serialized data.
    /// # Brief: matching payloads preserve coordinates, buttons, keys, drag files and form values.
    #[test]
    fn ut_converters_preserve_matching_serialized_data() {
        let converter = SerializedHtmlEventConverter;

        let mut held = MouseButtonSet::empty();
        held |= MouseButton::Primary;
        let mouse_data = SerializedMouseData::new(
            Some(MouseButton::Secondary),
            held,
            sample_coordinates(),
            Modifiers::CONTROL,
        );
        let mouse = converter.convert_mouse_data(&PlatformEventData::new(Box::new(mouse_data)));
        assert_eq!(mouse.client_coordinates(), ClientPoint::new(3.0, 4.0));
        assert_eq!(mouse.element_coordinates(), ElementPoint::new(5.0, 6.0));
        assert_eq!(mouse.trigger_button(), Some(MouseButton::Secondary));
        assert!(mouse.held_buttons().contains(MouseButton::Primary));
        assert!(mouse.modifiers().contains(Modifiers::CONTROL));

        let keyboard_data = SerializedKeyboardData::new(
            Key::Character("a".into()),
            Code::KeyA,
            Location::Standard,
            false,
            Modifiers::SHIFT,
            false,
        );
        let keyboard =
            converter.convert_keyboard_data(&PlatformEventData::new(Box::new(keyboard_data)));
        assert_eq!(keyboard.key(), Key::Character("a".into()));
        assert_eq!(keyboard.code(), Code::KeyA);
        assert!(keyboard.modifiers().contains(Modifiers::SHIFT));

        let drag_data = DesktopFileDragEvent {
            mouse: SerializedPointInteraction::new(
                None,
                MouseButtonSet::empty(),
                sample_coordinates(),
                Modifiers::default(),
            ),
            data_transfer: SerializedDataTransfer {
                items: vec![],
                files: vec![],
                effect_allowed: "all".into(),
                drop_effect: "none".into(),
            },
            files: vec![std::path::PathBuf::from("a.txt")],
        };
        let drag = converter.convert_drag_data(&PlatformEventData::new(Box::new(drag_data)));
        assert_eq!(drag.files().len(), 1);
        assert_eq!(drag.data_transfer().effect_allowed(), "all");
        assert_eq!(drag.client_coordinates(), ClientPoint::new(3.0, 4.0));

        let form_data = DesktopFormData::new(vec![("field".into(), FormValue::Text("v".into()))]);
        let form = converter.convert_form_data(&PlatformEventData::new(Box::new(form_data)));
        assert_eq!(form.value(), "");
        assert!(!form.valid());
        assert_eq!(form.values().len(), 1);
    }
}
