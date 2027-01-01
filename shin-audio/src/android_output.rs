//! Android: the sound output, opened again on the system's new output when the old one goes (Bluetooth headphones
//! connected or disconnected, a screen cast that takes the sound). kira 0.9's cpal backend aborts the game there:
//! cpal's Oboe stream reports a lost output twice (before and after it closes), and kira keeps room for one error and
//! `expect`s room for the next, in Oboe's callback, where a panic cannot unwind. While no stream plays, from the start
//! or later, the output's thread runs the mixer silently (`silent.rs`). Otherwise as kira's cpal backend.

use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use kira::manager::backend::Renderer;
use tracing::{debug, info, warn};

use crate::silent;

/// To the output's thread (a cpal stream stays on the thread that made it)
enum Event {
    /// The stream with this number reported an error: its output is gone, or going
    Failed(u64),
    Stop,
}

/// Each stream's callback in turn, and the output's thread without one: a stream that failed may run its callback a
/// little longer
type SharedRenderer = Arc<Mutex<Renderer>>;
type Stream<H> = <<H as HostTrait>::Device as DeviceTrait>::Stream;

/// How long the system gets to settle on its new output, and between the first tries to open it
const SETTLE: Duration = Duration::from_millis(300);
/// The first tries, over about 6 seconds
const TRIES: u32 = 20;
/// Between the later ones, which never end: a call or a cast can hold the output for long
const LATER: Duration = Duration::from_secs(5);

/// On `H`, the system's sound (the tests bring their own)
pub struct Output<H = cpal::Host> {
    /// Until started
    host: Option<H>,
    sample_rate: u32,
    events: Option<mpsc::Sender<Event>>,
}

impl<H: HostTrait + Send + 'static> Output<H> {
    /// The output and the sample rate to start with; without a system output it starts silently
    pub fn setup(host: H) -> (Self, u32) {
        let sample_rate = match default_output(&host) {
            Ok((_, config)) => config.sample_rate.0,
            Err(e) => {
                warn!("The sound output: {e:#}");
                silent::SAMPLE_RATE
            }
        };
        let output = Self {
            host: Some(host),
            sample_rate,
            events: None,
        };
        (output, sample_rate)
    }

    pub fn start(&mut self, renderer: Renderer) {
        let host = self.host.take().expect("the sound output started twice");
        let sample_rate = self.sample_rate;
        let (events, received) = mpsc::channel();
        self.events = Some(events.clone());
        std::thread::Builder::new()
            .name("sound-output".to_string())
            .spawn(move || {
                Player::new(host, sample_rate, renderer, events, Instant::now()).run(received)
            })
            .expect("could not start the sound output's thread");
    }
}

impl<H> Drop for Output<H> {
    fn drop(&mut self) {
        if let Some(events) = &self.events {
            let _ = events.send(Event::Stop);
        }
    }
}

/// The output's thread
struct Player<H: HostTrait> {
    host: H,
    /// The mixer's
    sample_rate: u32,
    renderer: SharedRenderer,
    events: mpsc::Sender<Event>,
    /// The playing one
    stream: Option<Stream<H>>,
    /// The last stream's: an error may still come from an earlier one
    number: u64,
    /// Without a stream: how far the mixer ran, the tries to open one so far, and the time of the next
    mixed: Instant,
    tries: u32,
    next_try: Instant,
}

impl<H: HostTrait> Player<H> {
    fn new(
        host: H,
        sample_rate: u32,
        renderer: Renderer,
        events: mpsc::Sender<Event>,
        now: Instant,
    ) -> Self {
        Self {
            host,
            sample_rate,
            renderer: Arc::new(Mutex::new(renderer)),
            events,
            stream: None,
            number: 0,
            mixed: now,
            tries: 0,
            next_try: now,
        }
    }

    /// Until the game's audio goes
    fn run(mut self, received: mpsc::Receiver<Event>) {
        loop {
            self.advance(Instant::now());
            let event = if self.stream.is_some() {
                received.recv().map_err(RecvTimeoutError::from)
            } else {
                received.recv_timeout(silent::STEP)
            };
            match event {
                Ok(Event::Failed(number)) => self.failed(number, Instant::now()),
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Without a stream: runs the mixer silently up to `now`, and tries to open one when it is time
    fn advance(&mut self, now: Instant) {
        if self.stream.is_some() {
            return;
        }
        if let Ok(mut renderer) = self.renderer.lock() {
            silent::run(&mut renderer, self.sample_rate, &mut self.mixed, now);
        }
        if now < self.next_try {
            return;
        }
        match self.open() {
            Ok(stream) => {
                info!("The sound output is open ({} Hz)", self.sample_rate);
                self.stream = Some(stream);
            }
            Err(e) => {
                self.tries += 1;
                if self.tries == 1 {
                    warn!("No sound output ({e:#}); the game goes on silently until one opens");
                } else {
                    debug!("No sound output, try {}: {e:#}", self.tries);
                }
                self.next_try = now + if self.tries < TRIES { SETTLE } else { LATER };
            }
        }
    }

    /// Drops the stream, if it is the one that failed: a lost output reports more than once, and maybe late
    fn failed(&mut self, number: u64, now: Instant) {
        if self.stream.is_none() || number != self.number {
            return;
        }
        self.stream = None;
        self.mixed = now;
        self.tries = 0;
        self.next_try = now + SETTLE;
    }

    /// A playing stream on the system's output
    fn open(&mut self) -> Result<Stream<H>> {
        let (device, config) = default_output(&self.host)?;
        if config.sample_rate.0 != self.sample_rate {
            self.sample_rate = config.sample_rate.0;
            // held briefly: a lost stream's callback at most finishes its buffer
            if let Ok(mut renderer) = self.renderer.lock() {
                renderer.on_change_sample_rate(self.sample_rate);
            }
        }
        self.number += 1;
        let number = self.number;
        let channels = config.channels as usize;
        let renderer = self.renderer.clone();
        let events = self.events.clone();
        let stream = device.build_output_stream(
            &config,
            move |data: &mut [f32], _| fill(data, channels, &renderer),
            move |e| {
                warn!("The sound output: {e}");
                let _ = events.send(Event::Failed(number));
            },
            None,
        )?;
        // one that does not start would neither run the mixer nor report an error
        stream.play().context("starting it")?;
        Ok(stream)
    }
}

/// The system's output and its settings
fn default_output<H: HostTrait>(host: &H) -> Result<(H::Device, cpal::StreamConfig)> {
    let device = host.default_output_device().context("no device")?;
    let config = device.default_output_config()?.config();
    Ok((device, config))
}

/// A stream's callback
fn fill(data: &mut [f32], channels: usize, renderer: &Mutex<Renderer>) {
    // a lost stream's last callback can overlap the next stream's, or the silent run: one of them plays silence
    let Ok(mut renderer) = renderer.try_lock() else {
        data.fill(0.0);
        return;
    };
    renderer.on_start_processing();
    for frame in data.chunks_exact_mut(channels) {
        let out = renderer.process();
        if channels == 1 {
            frame[0] = (out.left + out.right) / 2.0;
        } else {
            frame[0] = out.left;
            frame[1] = out.right;
            frame[2..].fill(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        convert::Infallible,
        iter::Empty,
        sync::atomic::{AtomicU32, Ordering},
    };

    use cpal::{
        BuildStreamError, Data, DefaultStreamConfigError, DeviceNameError, DevicesError,
        InputCallbackInfo, OutputCallbackInfo, PauseStreamError, PlayStreamError, SampleFormat,
        SampleRate, StreamConfig, StreamError, SupportedBufferSize, SupportedStreamConfig,
        SupportedStreamConfigRange, SupportedStreamConfigsError,
    };
    use kira::{
        Frame, OutputDestination,
        clock::clock_info::ClockInfoProvider,
        effect::Effect,
        manager::{AudioManager, AudioManagerSettings, backend::Backend},
        modulator::value_provider::ModulatorValueProvider,
        sound::{Sound, SoundData},
        track::{TrackBuilder, TrackId},
    };

    use super::*;

    /// Low, as the tests mix minutes
    const RATE: u32 = 1000;

    /// A system whose output the tests take away and give back
    #[derive(Default)]
    struct System {
        /// The output's sample rate, if there is one
        output: Option<u32>,
        play_fails: bool,
        /// Every stream's error callback: Oboe's can still come after the stream is dropped
        errors: Vec<Box<dyn FnMut(StreamError) + Send>>,
        /// Streams not dropped yet
        open: u32,
    }

    /// The host, its device and its streams
    struct Fake(Arc<Mutex<System>>);

    struct FakeStream(Arc<Mutex<System>>);

    impl HostTrait for Fake {
        type Devices = Empty<Fake>;
        type Device = Fake;

        fn is_available() -> bool {
            true
        }

        fn devices(&self) -> Result<Self::Devices, DevicesError> {
            unimplemented!()
        }

        fn default_input_device(&self) -> Option<Fake> {
            unimplemented!()
        }

        fn default_output_device(&self) -> Option<Fake> {
            // as on Android: always a device, whose settings say if it is there
            Some(Fake(self.0.clone()))
        }
    }

    impl DeviceTrait for Fake {
        type SupportedInputConfigs = Empty<SupportedStreamConfigRange>;
        type SupportedOutputConfigs = Empty<SupportedStreamConfigRange>;
        type Stream = FakeStream;

        fn name(&self) -> Result<String, DeviceNameError> {
            unimplemented!()
        }

        fn supported_input_configs(
            &self,
        ) -> Result<Self::SupportedInputConfigs, SupportedStreamConfigsError> {
            unimplemented!()
        }

        fn supported_output_configs(
            &self,
        ) -> Result<Self::SupportedOutputConfigs, SupportedStreamConfigsError> {
            unimplemented!()
        }

        fn default_input_config(&self) -> Result<SupportedStreamConfig, DefaultStreamConfigError> {
            unimplemented!()
        }

        fn default_output_config(&self) -> Result<SupportedStreamConfig, DefaultStreamConfigError> {
            let rate = self.0.lock().unwrap().output;
            let rate = rate.ok_or(DefaultStreamConfigError::DeviceNotAvailable)?;
            Ok(SupportedStreamConfig::new(
                2,
                SampleRate(rate),
                SupportedBufferSize::Unknown,
                SampleFormat::F32,
            ))
        }

        fn build_input_stream_raw<D, E>(
            &self,
            _: &StreamConfig,
            _: SampleFormat,
            _: D,
            _: E,
            _: Option<Duration>,
        ) -> Result<FakeStream, BuildStreamError>
        where
            D: FnMut(&Data, &InputCallbackInfo) + Send + 'static,
            E: FnMut(StreamError) + Send + 'static,
        {
            unimplemented!()
        }

        fn build_output_stream_raw<D, E>(
            &self,
            _: &StreamConfig,
            _: SampleFormat,
            // (cpal lets nobody else make its arguments: `fill` is tested by itself)
            _: D,
            error: E,
            _: Option<Duration>,
        ) -> Result<FakeStream, BuildStreamError>
        where
            D: FnMut(&mut Data, &OutputCallbackInfo) + Send + 'static,
            E: FnMut(StreamError) + Send + 'static,
        {
            let mut system = self.0.lock().unwrap();
            system.errors.push(Box::new(error));
            system.open += 1;
            Ok(FakeStream(self.0.clone()))
        }
    }

    impl StreamTrait for FakeStream {
        fn play(&self) -> Result<(), PlayStreamError> {
            if self.0.lock().unwrap().play_fails {
                return Err(PlayStreamError::DeviceNotAvailable);
            }
            Ok(())
        }

        fn pause(&self) -> Result<(), PauseStreamError> {
            unimplemented!()
        }
    }

    impl Drop for FakeStream {
        fn drop(&mut self) {
            self.0.lock().unwrap().open -= 1;
        }
    }

    /// Takes the mixer from kira
    struct Taken(Option<Renderer>);

    impl Backend for Taken {
        type Settings = ();
        type Error = Infallible;

        fn setup((): ()) -> Result<(Self, u32), Infallible> {
            Ok((Self(None), RATE))
        }

        fn start(&mut self, renderer: Renderer) -> Result<(), Infallible> {
            self.0 = Some(renderer);
            Ok(())
        }
    }

    /// On the main track: counts the frames mixed
    #[derive(Clone, Default)]
    struct Meter {
        frames: Arc<AtomicU32>,
        /// The last one the mixer changed to
        sample_rate: Arc<AtomicU32>,
    }

    impl Effect for Meter {
        fn on_change_sample_rate(&mut self, sample_rate: u32) {
            self.sample_rate.store(sample_rate, Ordering::Relaxed);
        }

        fn process(
            &mut self,
            input: Frame,
            _: f64,
            _: &ClockInfoProvider,
            _: &ModulatorValueProvider,
        ) -> Frame {
            self.frames.fetch_add(1, Ordering::Relaxed);
            input
        }
    }

    /// A sound of so many frames
    struct Blip(u32);

    impl SoundData for Blip {
        type Error = Infallible;
        type Handle = ();

        fn into_sound(self) -> Result<(Box<dyn Sound>, ()), Infallible> {
            Ok((Box::new(self), ()))
        }
    }

    impl Sound for Blip {
        fn output_destination(&mut self) -> OutputDestination {
            OutputDestination::Track(TrackId::Main)
        }

        fn process(&mut self, _: f64, _: &ClockInfoProvider, _: &ModulatorValueProvider) -> Frame {
            self.0 = self.0.saturating_sub(1);
            Frame::new(0.5, 0.25)
        }

        fn finished(&self) -> bool {
            self.0 == 0
        }
    }

    fn kira() -> (AudioManager<Taken>, Renderer, Meter) {
        let meter = Meter::default();
        let mut manager = AudioManager::<Taken>::new(AudioManagerSettings {
            main_track_builder: TrackBuilder::new().with_built_effect(Box::new(meter.clone())),
            capacities: Default::default(),
            backend_settings: (),
        })
        .unwrap();
        let renderer = manager.backend_mut().0.take().unwrap();
        (manager, renderer, meter)
    }

    /// The output's thread, step by step in a time of its own
    struct Game {
        system: Arc<Mutex<System>>,
        manager: AudioManager<Taken>,
        meter: Meter,
        player: Player<Fake>,
        received: mpsc::Receiver<Event>,
        now: Instant,
    }

    impl Game {
        fn start(system: System) -> Self {
            let system = Arc::new(Mutex::new(system));
            let (manager, renderer, meter) = kira();
            let (events, received) = mpsc::channel();
            let now = Instant::now();
            let player = Player::new(Fake(system.clone()), RATE, renderer, events, now);
            Self {
                system,
                manager,
                meter,
                player,
                received,
                now,
            }
        }

        /// As `Player::run`. Gives the frames mixed without a stream
        fn run(&mut self, time: Duration) -> u32 {
            let before = self.meter.frames.load(Ordering::Relaxed);
            let end = self.now + time;
            while self.now < end {
                while let Ok(Event::Failed(number)) = self.received.try_recv() {
                    self.player.failed(number, self.now);
                }
                self.now += silent::STEP;
                self.player.advance(self.now);
            }
            self.meter.frames.load(Ordering::Relaxed) - before
        }

        /// The stream made as the `number`th (from 1) reports an error
        fn fail(&self, number: usize) {
            fail(&self.system, number);
        }

        fn set_output(&self, sample_rate: Option<u32>) {
            self.system.lock().unwrap().output = sample_rate;
        }

        /// Streams made so far, and those open now
        fn streams(&self) -> (usize, u32) {
            let system = self.system.lock().unwrap();
            (system.errors.len(), system.open)
        }
    }

    fn fail(system: &Mutex<System>, number: usize) {
        system.lock().unwrap().errors[number - 1](StreamError::DeviceNotAvailable);
    }

    fn with_output() -> System {
        System {
            output: Some(RATE),
            ..System::default()
        }
    }

    /// (a frame can fall to the next step)
    #[track_caller]
    fn assert_frames(frames: u32, expected: u32) {
        assert!(frames.abs_diff(expected) <= 1, "{frames} of {expected}");
    }

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_game_started_without_an_output_runs_silently_until_one_opens() {
        let mut game = Game::start(System::default());
        assert_frames(game.run(SECOND), RATE);
        assert!(game.player.tries > 1);
        game.set_output(Some(RATE));
        game.run(SETTLE);
        assert_eq!(game.streams(), (1, 1));
        assert_eq!(game.run(SECOND), 0, "the stream runs the mixer now");
    }

    #[test]
    fn a_stream_that_does_not_start_is_dropped_and_tried_again() {
        let mut game = Game::start(System {
            play_fails: true,
            ..with_output()
        });
        assert_frames(game.run(SECOND), RATE);
        let (made, open) = game.streams();
        assert!(made > 1 && open == 0);
        game.system.lock().unwrap().play_fails = false;
        game.run(SETTLE);
        assert_eq!(game.streams(), (made + 1, 1));
    }

    #[test]
    fn only_the_playing_streams_error_opens_another() {
        let mut game = Game::start(with_output());
        game.run(SECOND);
        assert_eq!(game.streams(), (1, 1));
        // before and after it closes
        game.fail(1);
        game.fail(1);
        game.run(silent::STEP);
        assert_eq!(game.streams(), (1, 0));
        game.fail(1);
        game.run(SECOND);
        assert_eq!(game.streams(), (2, 1));
        // from Oboe's thread, late
        game.fail(1);
        assert_eq!(game.run(SECOND), 0);
        assert_eq!(game.streams(), (2, 1));
        game.fail(2);
        game.run(SECOND);
        assert_eq!(game.streams(), (3, 1));
    }

    #[test]
    fn sounds_go_on_while_the_output_stays_away_and_it_can_still_come_back() {
        let mut game = Game::start(with_output());
        game.run(SECOND);
        game.set_output(None);
        game.fail(1);
        assert_frames(game.run(60 * SECOND), 60 * RATE);
        let tries = game.player.tries;
        assert!((TRIES + 1..2 * TRIES).contains(&tries), "{tries} tries");
        // more than kira has room for, unless it frees the finished ones
        for _ in 0..3 * game.manager.sound_capacity() {
            game.manager.play(Blip(1)).unwrap();
            game.run(silent::STEP);
        }
        game.set_output(Some(RATE));
        game.run(LATER);
        assert_eq!(game.streams(), (2, 1));
    }

    #[test]
    fn the_mixer_takes_the_new_outputs_sample_rate() {
        let mut game = Game::start(with_output());
        game.run(SECOND);
        game.fail(1);
        game.run(SECOND);
        assert_eq!(
            game.meter.sample_rate.load(Ordering::Relaxed),
            0,
            "the same"
        );
        game.set_output(Some(2 * RATE));
        game.system.lock().unwrap().play_fails = true;
        game.fail(2);
        game.run(SECOND);
        assert_eq!(game.meter.sample_rate.load(Ordering::Relaxed), 2 * RATE);
        // also silently
        assert_frames(game.run(SECOND), 2 * RATE);
    }

    #[test]
    fn a_frozen_app_does_not_rush_through_its_sounds() {
        let mut game = Game::start(System::default());
        game.run(SECOND);
        game.now += 3600 * SECOND;
        assert_frames(game.run(silent::STEP), RATE);
        assert_frames(game.run(SECOND), RATE);
    }

    #[test]
    fn a_callback_mixes_or_plays_silence_while_another_mixes() {
        let (mut manager, renderer, _) = kira();
        manager.play(Blip(u32::MAX)).unwrap();
        let renderer = Mutex::new(renderer);
        let mut data = [1.0; 4];
        fill(&mut data, 2, &renderer);
        assert_eq!(data, [0.5, 0.25, 0.5, 0.25]);
        fill(&mut data, 1, &renderer);
        assert_eq!(data, [0.375; 4]);
        let _other = renderer.lock().unwrap();
        fill(&mut data, 2, &renderer);
        assert_eq!(data, [0.0; 4]);
    }

    #[track_caller]
    fn wait(done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < 10 * SECOND);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The thread itself, in real time
    #[test]
    fn the_thread_opens_a_lost_output_again_and_ends_with_the_game() {
        for system in [with_output(), System::default()] {
            let has_output = system.output.is_some();
            let system = Arc::new(Mutex::new(system));
            let (mut output, sample_rate) = Output::setup(Fake(system.clone()));
            let expected = if has_output {
                RATE
            } else {
                silent::SAMPLE_RATE
            };
            assert_eq!(sample_rate, expected);
            let (_manager, renderer, meter) = kira();
            output.start(renderer);
            if has_output {
                let streams = || system.lock().unwrap().errors.len();
                wait(|| streams() == 1);
                fail(&system, 1);
                fail(&system, 1);
                wait(|| streams() == 2);
            } else {
                wait(|| meter.frames.load(Ordering::Relaxed) > 0);
            }
            drop(output);
            // the thread had the others
            wait(|| Arc::strong_count(&system) == 1);
            assert_eq!(system.lock().unwrap().open, 0);
        }
    }
}
