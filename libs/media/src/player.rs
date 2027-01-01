use std::collections::VecDeque;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::audio::{self, Audio};
use crate::convert::{Converter, Shown};
use crate::mp4::{Codec, Kind, Reader};
use crate::{Planes, Transfer};

#[cfg(target_os = "android")]
use crate::mediacodec::Decoder as Hw;
#[cfg(target_os = "linux")]
use crate::vaapi::Decoder as Hw;

/// Converted frames waiting for their time; more would only hold GPU memory.
const AHEAD: usize = 3;

/// What a [`Player`] has done so far, for a stats overlay: counters since the
/// stream started and what it decodes now.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct Stats {
    /// "H.264" or "HEVC"; empty until the stream's header has arrived.
    pub codec: &'static str,
    /// The decoded picture, px.
    pub size: (u32, u32),
    pub ten_bit: bool,
    /// "SDR", "PQ" (HDR10) or "HLG".
    pub transfer: &'static str,
    /// Decoded by the GPU, not the CPU.
    pub hardware: bool,
    /// Decoded frames reach the screen without a copy through memory.
    pub zero_copy: bool,
    /// Stream bytes read.
    pub bytes: u64,
    /// Frames decoded and converted, and the time spent on it.
    pub decoded: u64,
    pub decode_time: Duration,
    /// Frames shown, and frames skipped because they were late.
    pub shown: u64,
    pub dropped: u64,
    /// Converted frames waiting for their time.
    pub ready: usize,
    /// Seconds of sound waiting to play; `None` without sound.
    pub sound: Option<f64>,
    /// Frames per second, from the first 25 timestamps in the stream; `None` until they arrive.
    pub frame_rate: Option<f64>,
}

/// Plays one fragmented MP4 stream (H.264 + AAC): demuxes, decodes in
/// hardware and plays the sound, on its own threads. Cheap to clone; playback
/// stops when the last clone drops. Seeking is a new player on a new stream.
#[derive(Clone)]
pub struct Player(Arc<Handle>);

struct Handle(Arc<Shared>);

impl Drop for Handle {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
        self.0.cond.notify_all();
    }
}

struct Shared {
    /// Where the stream starts in the movie, seconds.
    start: f64,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    volume: Arc<AtomicU32>,
    audio: OnceLock<Option<Arc<Audio>>>,
    frames: Mutex<Frames<Shown>>,
    cond: Condvar,
    error: Mutex<Option<String>>,
    /// The decode thread's side of [`Stats`].
    decoding: Mutex<Stats>,
    bytes: AtomicU64,
}

trait Timed {
    fn pts(&self) -> f64;
}

impl Timed for Shown {
    fn pts(&self) -> f64 {
        self.pts
    }
}

/// What the audio output says, for [`Frames::advance`].
struct Sound {
    /// Stream time it has played up to; `None` before it starts.
    clock: Option<f64>,
    /// It has played everything it will get.
    drained: bool,
}

/// Decoded frames and the clock that picks which one shows.
struct Frames<T> {
    queue: VecDeque<T>,
    current: Option<T>,
    /// The clock without sound: pts at `since`, or frozen at `.0` while paused.
    /// Streams with sound switch to it once the sound runs out before the picture.
    wall: Option<(f64, Option<Instant>)>,
    demuxed: bool,
    decoded: bool,
    shown: u64,
    dropped: u64,
    pace: Option<Pace>,
}

/// The clock frames are picked by. Each paint reaches the screen a refresh after
/// the last however unevenly paints run, so it steps a whole refresh per paint
/// and eases towards the stream clock: jitter can't move a frame boundary from
/// one refresh to the next. It also keeps boundaries clear of refreshes.
struct Pace {
    t: f64,
    /// Recent paints; they tell the refresh rate.
    paints: VecDeque<Instant>,
    /// The refresh period in stream time, locked to the stream clock.
    period: f64,
    /// Added to `t` when picking, within half a refresh.
    offset: f64,
    /// Whether to place the next frame afresh: at the start and at a new rate.
    center: bool,
}

impl Pace {
    fn new(t: f64) -> Pace {
        Pace {
            t: t - 1.0 / 60.0,
            paints: VecDeque::new(),
            period: 1.0 / 60.0,
            offset: 0.0,
            center: true,
        }
    }

    /// The steady time for a paint at `now`, given the stream clock `raw`.
    fn step(&mut self, raw: f64, now: Instant) -> f64 {
        // Paints stop while nothing moves, as when paused.
        let idle = self
            .paints
            .back()
            .is_some_and(|&p| now.duration_since(p).as_secs_f64() > 0.1);
        if idle {
            self.paints.clear();
        }
        self.paints.push_back(now);
        if self.paints.len() > 48 {
            self.paints.pop_front();
        }
        if self.paints.len() >= 12 {
            let span = now.duration_since(self.paints[0]).as_secs_f64();
            let rate = span / (self.paints.len() - 1) as f64;
            // A new refresh rate; the loop below trims smaller errors.
            if (rate - self.period).abs() > self.period * 0.15 {
                self.period = rate;
                self.center = true;
            }
        }
        let steady = self.t + self.period;
        let err = raw - steady;
        // A seek or a stall: start over from the stream clock.
        if idle || err.abs() > 2.0 * self.period {
            self.t = raw;
        } else {
            // A critically damped phase-locked loop.
            self.t = steady + err * 0.02;
            self.period += err * 0.0001;
        }
        self.t
    }

    /// Moves the picking point when asked to or when the next frame is due within
    /// an eighth of a refresh of it, where jitter would decide which refresh shows the frame,
    /// so that frame falls a quarter refresh before it: clear of both the
    /// refresh before and, with 24 fps at 60 Hz, the boundary half a refresh on.
    fn clear(&mut self, next: f64) {
        let d = next - (self.t + self.offset);
        if self.center || d.abs() < self.period / 8.0 {
            self.center = false;
            self.offset += d + self.period / 4.0;
            self.offset -= (self.offset / self.period).round() * self.period;
        }
    }
}

impl<T> Default for Frames<T> {
    fn default() -> Self {
        Frames {
            queue: VecDeque::new(),
            current: None,
            wall: None,
            demuxed: false,
            decoded: false,
            shown: 0,
            dropped: 0,
            pace: None,
        }
    }
}

impl<T: Timed + Clone> Frames<T> {
    /// Stream time now, `None` before playback starts.
    fn clock(&self, sound: Option<&Sound>) -> Option<f64> {
        let wall = self
            .wall
            .map(|(t, since)| t + since.map_or(0.0, |s| s.elapsed().as_secs_f64()));
        match sound {
            Some(s) if self.wall.is_none() => s.clock,
            _ => wall,
        }
    }

    /// Moves to the frame due now and returns it.
    fn advance(&mut self, sound: Option<&Sound>, paused: bool) -> Option<T> {
        self.advance_at(sound, paused, Instant::now())
    }

    fn advance_at(&mut self, sound: Option<&Sound>, paused: bool, now: Instant) -> Option<T> {
        if let Some(s) = sound
            && self.wall.is_none()
            && self.demuxed
            && s.drained
            && let Some(t) = s.clock
        {
            self.wall = Some((t, (!paused).then(Instant::now)));
        }
        match self.clock(sound) {
            None => {
                self.pace = None;
                if self.current.is_none() {
                    self.current = self.queue.pop_front();
                    self.shown += self.current.is_some() as u64;
                }
            }
            Some(raw) => {
                let pace = match &mut self.pace {
                    Some(p) if !paused => p,
                    p => p.insert(Pace::new(raw)),
                };
                let mut t = pace.step(raw, now);
                if let Some(next) = self.queue.front() {
                    pace.clear(next.pts());
                }
                t += pace.offset;
                let mut popped = 0;
                while self.queue.front().is_some_and(|n| n.pts() <= t) {
                    self.current = self.queue.pop_front();
                    popped += 1;
                }
                if popped > 0 {
                    self.shown += 1;
                    self.dropped += popped - 1;
                }
            }
        }
        self.current.clone()
    }

    fn set_paused(&mut self, paused: bool) {
        if let Some((t, since)) = &mut self.wall {
            match (paused, *since) {
                (true, Some(at)) => (*t, *since) = (*t + at.elapsed().as_secs_f64(), None),
                (false, None) => *since = Some(Instant::now()),
                _ => {}
            }
        }
    }

    /// Drops frames made on a GPU that's gone.
    fn clear(&mut self) {
        self.queue.clear();
        self.current = None;
    }
}

enum Msg {
    Sample(Vec<u8>, f64),
    End,
}

impl Shared {
    fn fail(&self, e: String) {
        log::error!("playback: {e}");
        self.error.lock().unwrap().get_or_insert(e);
        self.stop.store(true, Ordering::Relaxed);
        self.cond.notify_all();
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn sound(&self) -> Option<Sound> {
        let a = self.audio.get()?.as_ref()?;
        Some(Sound {
            clock: a.go.load(Ordering::Relaxed).then(|| a.clock()).flatten(),
            drained: a.is_empty(),
        })
    }
}

impl Player {
    /// Starts playing `source`, a stream that begins `start` seconds into the movie.
    pub fn new(source: impl Read + Send + 'static, start: f64) -> Player {
        let shared = Arc::new(Shared {
            start,
            stop: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            volume: Arc::new(AtomicU32::new(1f32.to_bits())),
            audio: OnceLock::new(),
            frames: Mutex::new(Frames::default()),
            cond: Condvar::new(),
            error: Mutex::new(None),
            decoding: Mutex::new(Stats::default()),
            bytes: AtomicU64::new(0),
        });
        let s = shared.clone();
        std::thread::Builder::new()
            .name("demux".into())
            .spawn(move || {
                if let Err(e) = demux(&s, source) {
                    s.fail(e);
                }
                s.frames.lock().unwrap().demuxed = true;
            })
            .expect("spawn demux thread");
        Player(Arc::new(Handle(shared)))
    }

    fn shared(&self) -> &Shared {
        &self.0.0
    }

    /// Position in the movie, seconds.
    pub fn position(&self) -> f64 {
        let s = self.shared();
        let sound = s.sound();
        let f = s.frames.lock().unwrap();
        let t = f
            .clock(sound.as_ref())
            .or(f.current.as_ref().map(|c| c.pts))
            .unwrap_or(0.0);
        s.start + t.max(0.0)
    }

    pub fn paused(&self) -> bool {
        self.shared().paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        let s = self.shared();
        s.paused.store(paused, Ordering::Relaxed);
        s.frames.lock().unwrap().set_paused(paused);
    }

    /// Linear gain, 1 is unchanged.
    pub fn set_volume(&self, v: f32) {
        self.shared().volume.store(v.to_bits(), Ordering::Relaxed);
    }

    /// Why playback stopped, if it failed.
    pub fn error(&self) -> Option<String> {
        self.shared().error.lock().unwrap().clone()
    }

    /// Everything in the stream has been shown and heard, or playback failed.
    pub fn ended(&self) -> bool {
        let s = self.shared();
        let f = s.frames.lock().unwrap();
        let heard = match s.audio.get() {
            Some(Some(a)) => a.is_empty(),
            _ => true,
        };
        s.error.lock().unwrap().is_some() || f.demuxed && f.decoded && f.queue.is_empty() && heard
    }

    pub fn stats(&self) -> Stats {
        let s = self.shared();
        let mut st = s.decoding.lock().unwrap().clone();
        st.bytes = s.bytes.load(Ordering::Relaxed);
        st.sound = s.audio.get().and_then(|a| a.as_ref()).map(|a| a.queued());
        let f = s.frames.lock().unwrap();
        (st.shown, st.dropped, st.ready) = (f.shown, f.dropped, f.queue.len());
        st
    }

    /// The frame to show now, moving on as the clock passes the next one's time.
    pub fn frame(&self) -> Option<Shown> {
        let s = self.shared();
        let sound = s.sound();
        let shown = s
            .frames
            .lock()
            .unwrap()
            .advance(sound.as_ref(), self.paused());
        s.cond.notify_all();
        shown
    }
}

/// Frames per second from timestamps in decode order: the mean of the gaps
/// near the median, so a skipped or repeated frame doesn't count but
/// millisecond timestamps (gaps of 41 and 42 ms at 24 fps) average out.
fn frame_rate(pts: &mut [f64]) -> Option<f64> {
    pts.sort_by(f64::total_cmp);
    let mut gaps: Vec<f64> = pts.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f64::total_cmp);
    let median = gaps[gaps.len() / 2];
    let near: Vec<f64> = gaps
        .iter()
        .copied()
        .filter(|g| (g - median).abs() < median / 4.0)
        .collect();
    let gap = near.iter().sum::<f64>() / near.len() as f64;
    (median > 0.0).then_some(1.0 / gap)
}

/// Counts the bytes read through it into [`Shared::bytes`].
struct Counted<'a, R>(R, &'a Shared);

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(buf)?;
        self.1.bytes.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

fn demux(s: &Arc<Shared>, source: impl Read) -> Result<(), String> {
    let mut r = Reader::new(Counted(source, s)).map_err(|e| format!("reading the stream: {e}"))?;
    let video = r.tracks.iter().find_map(|t| match &t.kind {
        Kind::Video {
            codec,
            config,
            width,
            height,
        } => Some((t.id, *codec, config.clone(), (*width, *height))),
        _ => None,
    });
    let sound = r.tracks.iter().find_map(|t| match &t.kind {
        Kind::Audio {
            rate,
            channels,
            config,
        } => Some((t.id, *rate, *channels as usize, config.clone())),
        _ => None,
    });
    let mut aac = None;
    let audio = match &sound {
        Some((_, rate, channels, config)) => {
            aac = Some(audio::Aac::new(config)?);
            let out = audio::open(
                *rate,
                *channels,
                s.paused.clone(),
                s.volume.clone(),
                s.stop.clone(),
            );
            // A missing or busy output shouldn't stop the picture.
            out.inspect_err(|e| log::warn!("playing without sound: {e}"))
                .ok()
        }
        None => None,
    };
    let _ = s.audio.set(audio.clone());
    let tx = match &video {
        Some((_, codec, config, size)) => {
            let (tx, rx) = sync_channel(256);
            let (s2, codec, config, size) = (s.clone(), *codec, config.clone(), *size);
            std::thread::Builder::new()
                .name("video decode".into())
                .spawn(move || {
                    if let Err(e) = decode(&s2, codec, &config, size, rx) {
                        s2.fail(e);
                    }
                    s2.frames.lock().unwrap().decoded = true;
                })
                .map_err(|e| e.to_string())?;
            Some(tx)
        }
        None => {
            s.frames.lock().unwrap().decoded = true;
            if let Some(a) = &audio {
                a.go.store(true, Ordering::Relaxed);
            }
            None
        }
    };
    let send = |tx: &SyncSender<Msg>, m| tx.send(m).map_err(|_| ());
    let mut pcm = Vec::new();
    let mut pts = Vec::new();
    while !s.stopped() {
        let Some(sample) = r.sample().map_err(|e| format!("reading the stream: {e}"))? else {
            break;
        };
        if let Some(tx) = &tx
            && video.as_ref().is_some_and(|v| v.0 == sample.track)
        {
            if pts.len() < 25 {
                pts.push(sample.pts);
                if pts.len() == 25 {
                    s.decoding.lock().unwrap().frame_rate = frame_rate(&mut pts);
                }
            }
            if send(tx, Msg::Sample(sample.data, sample.pts)).is_err() {
                break;
            }
        } else if let (Some(a), Some(dec), Some(snd)) = (&audio, &mut aac, &sound)
            && snd.0 == sample.track
        {
            let (samples, ch) = dec.decode(&sample.data);
            pcm.clear();
            audio::remix(samples, ch, a.channels, &mut pcm);
            a.push(sample.pts, &pcm, &s.stop);
        }
    }
    if let Some(tx) = &tx {
        let _ = send(tx, Msg::End);
    }
    Ok(())
}

fn decode(
    s: &Arc<Shared>,
    codec: Codec,
    config: &[u8],
    (width, height): (u32, u32),
    rx: Receiver<Msg>,
) -> Result<(), String> {
    // The window sets the GPU up shortly after start.
    let (device, queue) = loop {
        if s.stopped() {
            return Ok(());
        }
        if let Some(g) = dfui::gpu() {
            break g;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut conv = Converter::new(device, queue);
    let mut dec = Hw::new(codec, config, width, height)?;
    s.decoding.lock().unwrap().codec = match codec {
        Codec::H264 => "H.264",
        Codec::Hevc => "HEVC",
        Codec::Av1 => "AV1",
    };
    for msg in rx {
        if s.stopped() {
            break;
        }
        let mut busy = Instant::now();
        match msg {
            Msg::Sample(data, pts) => dec.decode(&data, pts)?,
            Msg::End => dec.finish()?,
        }
        while let Some(frame) = dec.frame() {
            if let Some((d, q)) = dfui::gpu()
                && d != conv.device
            {
                conv = Converter::new(d, q);
                s.frames.lock().unwrap().clear();
            }
            let Some(shown) = conv.convert(&frame, dfui::hdr()) else {
                if conv.import_failed {
                    dec.copy_frames();
                }
                continue;
            };
            {
                let mut st = s.decoding.lock().unwrap();
                st.size = (frame.width, frame.height);
                st.ten_bit = frame.color.bits > 8;
                st.transfer = match frame.color.transfer {
                    Transfer::Sdr => "SDR",
                    Transfer::Pq => "PQ",
                    Transfer::Hlg => "HLG",
                };
                st.hardware = dec.hardware();
                st.zero_copy = !matches!(frame.planes, Planes::Cpu { .. });
                st.decoded += 1;
                st.decode_time += busy.elapsed();
            }
            busy = Instant::now();
            let mut f = s.frames.lock().unwrap();
            while f.queue.len() >= AHEAD && !s.stopped() {
                f = s
                    .cond
                    .wait_timeout(f, Duration::from_millis(100))
                    .unwrap()
                    .0;
            }
            if f.wall.is_none() && !matches!(s.audio.get(), Some(Some(_))) {
                let since = (!s.paused.load(Ordering::Relaxed)).then(Instant::now);
                f.wall = Some((shown.pts, since));
            }
            f.queue.push_back(shown);
            if let Some(Some(a)) = s.audio.get() {
                a.go.store(true, Ordering::Relaxed);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Timed for f64 {
        fn pts(&self) -> f64 {
            *self
        }
    }

    fn frames(pts: &[f64]) -> Frames<f64> {
        Frames {
            queue: pts.iter().copied().collect(),
            ..Frames::default()
        }
    }

    fn sound(clock: f64, drained: bool) -> Sound {
        Sound {
            clock: Some(clock),
            drained,
        }
    }

    #[test]
    fn shows_the_first_frame_before_the_clock_starts() {
        let mut f = frames(&[0.1, 0.2]);
        let silent = Sound {
            clock: None,
            drained: false,
        };
        assert_eq!(f.advance(Some(&silent), false), Some(0.1));
        assert_eq!(f.advance(Some(&silent), false), Some(0.1));
    }

    #[test]
    fn follows_the_audio_clock_and_skips_late_frames() {
        let mut f = frames(&[0.0, 0.04, 0.08, 0.12]);
        assert_eq!(f.advance(Some(&sound(0.05, false)), false), Some(0.04));
        assert_eq!(f.advance(Some(&sound(0.13, false)), false), Some(0.12));
        assert!(f.queue.is_empty());
        assert_eq!((f.shown, f.dropped), (2, 2));
        assert_eq!(f.advance(Some(&sound(0.15, false)), false), Some(0.12));
        assert_eq!(
            (f.shown, f.dropped),
            (2, 2),
            "a frame held is not shown again"
        );
    }

    /// How many refreshes each frame of a 24 fps film stays up at `hz`, with
    /// paints up to 12 ms late and the sound clock, read as they run, off by
    /// up to 2 ms.
    fn cadence(hz: f64) -> Vec<u32> {
        let pts: Vec<f64> = (0..240).map(|i| i as f64 / 24.0).collect();
        let mut f = frames(&pts);
        let start = Instant::now();
        let mut seed = 1u64;
        let mut jitter = |ms: f64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64 * ms / 1e3
        };
        let mut held = Vec::new();
        let mut last = None;
        for k in 0..(9.0 * hz) as u32 {
            let paint = k as f64 / hz + jitter(12.0);
            let now = start + Duration::from_secs_f64(paint);
            let clock = paint + jitter(4.0) - 0.002;
            let shown = f.advance_at(Some(&sound(clock, false)), false, now);
            if shown != last {
                held.push(0);
                last = shown;
            }
            *held.last_mut().unwrap() += 1;
        }
        // Past the first 3 s, which settle the loop, and the last frame.
        held[72..held.len() - 1].to_vec()
    }

    #[test]
    fn film_keeps_its_cadence_despite_jitter() {
        let at60 = cadence(60.0);
        assert!(
            at60.windows(2).all(|w| w == [2, 3] || w == [3, 2]),
            "3:2 at 60 Hz: {at60:?}"
        );
        let at24 = cadence(24.0);
        assert!(
            at24.iter().all(|&n| n == 1),
            "one refresh each at 24 Hz: {at24:?}"
        );
    }

    #[test]
    fn frame_rate_ignores_odd_gaps() {
        // 23.976 fps in B-frame decode order, with one frame lost and one repeated.
        let gap = 1001.0 / 24000.0;
        let mut pts: Vec<f64> = (0..25)
            .map(|i| gap * [0, 3, 1, 2][i % 4] as f64 + gap * (i / 4 * 4) as f64)
            .collect();
        pts.remove(6);
        pts.push(pts[9]);
        let fps = frame_rate(&mut pts).unwrap();
        assert!((fps - 23.976).abs() < 0.001, "{fps}");
        // 24 fps with timestamps in whole milliseconds.
        let mut ms: Vec<f64> = (0..25)
            .map(|i| (i as f64 / 24.0 * 1000.0).round() / 1000.0)
            .collect();
        let fps = frame_rate(&mut ms).unwrap();
        assert!((fps - 24.0).abs() < 0.01, "{fps}");
    }

    #[test]
    fn waits_for_sound_that_is_still_coming() {
        // Starved mid-stream: the picture holds with the sound.
        let mut f = frames(&[0.0, 1.0]);
        assert_eq!(f.advance(Some(&sound(0.5, true)), false), Some(0.0));
        assert!(f.wall.is_none());
    }

    #[test]
    fn plays_past_the_end_of_the_sound() {
        let mut f = frames(&[0.0, 1.0, 1.02]);
        f.demuxed = true;
        assert_eq!(f.advance(Some(&sound(0.98, true)), false), Some(0.0));
        assert!(f.wall.is_some(), "switched to the wall clock");
        std::thread::sleep(Duration::from_millis(60));
        // The sound output keeps reporting where it stopped.
        assert_eq!(f.advance(Some(&sound(0.98, true)), false), Some(1.02));
        assert!(f.queue.is_empty());
    }

    #[test]
    fn the_wall_clock_stops_while_paused() {
        let mut f = frames(&[0.0, 0.03]);
        f.wall = Some((0.0, None));
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(f.advance(None, true), Some(0.0));
        f.set_paused(false);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(f.advance(None, false), Some(0.03));
    }

    #[test]
    fn a_new_gpu_drops_old_frames() {
        let mut f = frames(&[0.0, 0.1]);
        f.advance(None, false);
        f.clear();
        assert_eq!(f.advance(None, false), None);
    }
}
