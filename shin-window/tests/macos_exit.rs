//! Exercise a real LoopExiting without a preceding CloseRequested.
#[cfg(target_os = "macos")]
fn main() {
    use std::{cell::Cell, rc::Rc, time::Duration};

    use enum_map::EnumMap;
    use shin_input::{ActionState, DummyAction, Pointer};
    use shin_render::render_pass::RenderPass;
    use shin_window::{AppContext, RenderContext, ShinApp};

    struct Probe(Rc<Cell<u32>>);

    impl ShinApp for Probe {
        type Parameters = Rc<Cell<u32>>;
        type EventType = ();
        type ActionType = DummyAction;

        fn init(context: AppContext<Self>, calls: Self::Parameters) -> anyhow::Result<Self> {
            context.event_loop.exit();
            Ok(Self(calls))
        }

        fn custom_event(&mut self, _: AppContext<Self>, _: ()) {}

        fn update(
            &mut self,
            _: AppContext<Self>,
            _: EnumMap<DummyAction, ActionState>,
            _: Pointer,
            _: Duration,
            _: &mut wgpu::CommandEncoder,
        ) {
        }

        fn render(&mut self, _: RenderContext, _: &mut RenderPass) {}

        fn exiting(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    shin_tasks::create_task_pools();
    let calls = Rc::new(Cell::new(0));
    shin_window::run_window::<Probe>(calls.clone());
    assert_eq!(calls.get(), 1);
}

#[cfg(not(target_os = "macos"))]
fn main() {}
