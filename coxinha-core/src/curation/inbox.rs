//! Unnamed voices of every recording that still has audio (spec 0149).
//! Read-only: grouping decides what is shown together, never who it is.
use super::*;
use crate::processing::{latest_report, median, speaker_levels, SpeakerLevel};
use crate::store::retention::{self, Policy};

/// Between voices of one person (0.69 and up) and of different people (0.58
/// and down) in the check behind spec 0149.
pub const SAME_VOICE: f32 = 0.65;
/// Same rules as `speakerNoise.ts` (spec 0120 P5).
const BRIEF_SPEECH_MS: u64 = 15_000;
const BRIEF_SHARE: f64 = 0.01;
const BLEED_DB: f64 = 15.0;
const EXCERPT_MS: u64 = 12_000;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnnamedVoice {
    pub meeting_id: String,
    pub title: String,
    pub created_at: String,
    pub job: String,
    pub track: String,
    pub speaker: String,
    pub speech_ms: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    /// Unix seconds; None while the audio is kept.
    pub remove_after: Option<u64>,
    #[serde(skip)]
    print: Option<(String, Vec<f32>)>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInbox {
    pub groups: Vec<Vec<UnnamedVoice>>,
    /// Recordings that could not be read.
    pub skipped: usize,
}

fn unit(mut v: Vec<f32>) -> Option<Vec<f32>> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    (norm.is_finite() && norm > 0.).then(|| {
        v.iter_mut().for_each(|x| *x /= norm);
        v
    })
}
fn similarity(a: &UnnamedVoice, b: &UnnamedVoice) -> Option<f32> {
    let ((space_a, a), (space_b, b)) = (a.print.as_ref()?, b.print.as_ref()?);
    (space_a == space_b && a.len() == b.len()).then(|| a.iter().zip(b).map(|(x, y)| x * y).sum())
}
/// Complete linkage, closest pair first. `near[i][j]` (i < j) is the lowest
/// similarity across two groups; None keeps them apart.
fn group(voices: Vec<UnnamedVoice>) -> Vec<Vec<UnnamedVoice>> {
    let count = voices.len();
    let mut near = vec![vec![None::<f32>; count]; count];
    for i in 0..count {
        for j in i + 1..count {
            let (a, b) = (&voices[i], &voices[j]);
            let apart = a.job == b.job && a.track == b.track;
            near[i][j] = similarity(a, b).filter(|score| !apart && *score >= SAME_VOICE);
        }
    }
    let mut groups: Vec<_> = voices.into_iter().map(|v| vec![v]).collect();
    loop {
        let mut best: Option<(f32, usize, usize)> = None;
        for (i, row) in near.iter().enumerate() {
            for (j, score) in row.iter().enumerate() {
                if let Some(score) = score.filter(|s| best.is_none_or(|(top, ..)| *s > top)) {
                    best = Some((score, i, j));
                }
            }
        }
        let Some((_, i, j)) = best else {
            groups.retain(|g| !g.is_empty());
            return groups;
        };
        let joined = std::mem::take(&mut groups[j]);
        groups[i].extend(joined);
        for k in (0..count).filter(|k| *k != i && *k != j) {
            let far = near[j.min(k)][j.max(k)].take();
            let own = &mut near[i.min(k)][i.max(k)];
            *own = own.zip(far).map(|(a, b)| a.min(b));
        }
        near[i][j] = None;
    }
}
/// Microphone clusters far below the loudest talker of the track.
fn bleed(speech: &BTreeMap<(String, String), u64>, levels: &[SpeakerLevel]) -> BTreeSet<String> {
    let level = |speaker: &str| {
        let own = levels.iter().filter(|l| l.speaker == speaker);
        median(own.map(|l| l.level_db).collect())
    };
    let mic = || speech.iter().filter(|((track, _), _)| track == "mic");
    let Some(owner) = mic().max_by_key(|(_, ms)| **ms).map(|((_, s), _)| s) else {
        return BTreeSet::new();
    };
    let Some(top) = level(owner) else {
        return BTreeSet::new();
    };
    mic()
        .filter(|((_, s), _)| s != owner && level(s).is_some_and(|own| top - own >= BLEED_DB))
        .map(|((_, s), _)| s.clone())
        .collect()
}

/// Reads the library through its own connections, so a caller can scan it
/// without holding the library actor.
pub struct InboxReader<'a> {
    pub db: &'a rusqlite::Connection,
    pub profiles: &'a rusqlite::Connection,
    pub root: &'a std::path::Path,
}
impl InboxReader<'_> {
    pub fn read(&self, policy: Policy) -> Result<VoiceInbox> {
        let mut q = self.db.prepare("SELECT id,title,created_at FROM meeting WHERE capture_state IN ('finished','interrupted') ORDER BY rowid DESC")?;
        let meetings = q
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<(String, String, String)>>>()?;
        let (mut voices, mut skipped) = (Vec::new(), 0);
        for (id, title, created_at) in meetings {
            if retention::removed(self.root, &id) {
                continue;
            }
            match self.unnamed_voices(&id, &title, &created_at, policy) {
                Ok(found) => voices.extend(found),
                Err(_) => skipped += 1,
            }
        }
        let mut groups = group(voices);
        for voices in &mut groups {
            voices.sort_by_key(|v| (v.remove_after.unwrap_or(u64::MAX), v.start_ms));
        }
        groups.sort_by_key(|voices| {
            let speech: u64 = voices.iter().map(|v| v.speech_ms).sum();
            (
                voices[0].remove_after.unwrap_or(u64::MAX),
                std::cmp::Reverse(speech),
            )
        });
        Ok(VoiceInbox { groups, skipped })
    }
    pub(super) fn unnamed_voices(
        &self,
        meeting: &str,
        title: &str,
        created_at: &str,
        policy: Policy,
    ) -> Result<Vec<UnnamedVoice>> {
        let Some(report) = latest_report(self.db, self.profiles, meeting)? else {
            return Ok(vec![]);
        };
        let decided: BTreeSet<_> = report
            .assignments
            .iter()
            .filter(|a| a.state == "confirmed" || a.state == "rejected")
            .filter_map(|a| Some((a.track.clone()?, a.speaker.clone())))
            .collect();
        let mut speech: BTreeMap<(String, String), u64> = BTreeMap::new();
        let mut tracks: BTreeMap<&str, u64> = BTreeMap::new();
        for t in &report.turns {
            let ms = t.end_ms.saturating_sub(t.start_ms);
            *tracks.entry(&t.track).or_default() += ms;
            if !t.speaker.to_lowercase().contains("unknown") && !t.speaker.trim().is_empty() {
                *speech
                    .entry((t.track.clone(), t.speaker.clone()))
                    .or_default() += ms;
            }
        }
        let open: Vec<_> = speech
            .iter()
            .filter(|((track, speaker), ms)| {
                **ms >= BRIEF_SPEECH_MS
                    && **ms as f64 >= BRIEF_SHARE * tracks[track.as_str()] as f64
                    && !decided.contains(&(track.clone(), speaker.clone()))
            })
            .collect();
        if open.is_empty() {
            return Ok(vec![]);
        }
        let quiet = if open.iter().any(|((track, _), _)| track == "mic") {
            bleed(&speech, &speaker_levels(self.root, meeting, &report)?)
        } else {
            BTreeSet::new()
        };
        let state = retention::read_state(self.root, meeting)?;
        // Removed while this scan ran.
        if state.purged_at.is_some() {
            return Ok(vec![]);
        }
        let remove_after = state.remove_after(policy, retention::kept(self.root, meeting));
        let mut stored = self.profiles.prepare(
            "SELECT space_json,vector_json FROM processed_candidate WHERE job_id=?1 AND turn_id=?2",
        )?;
        let mut voices = Vec::new();
        for ((track, speaker), ms) in open {
            if track == "mic" && quiet.contains(speaker) {
                continue;
            }
            let mut clean: Vec<_> = report
                .turns
                .iter()
                .filter(|t| t.track == *track && t.speaker == *speaker && t.end_ms > t.start_ms)
                .filter(|t| {
                    !report.turns.iter().any(|o| {
                        o.id != t.id
                            && o.track == *track
                            && o.start_ms < t.end_ms
                            && o.end_ms > t.start_ms
                    })
                })
                .collect();
            clean.sort_by_key(|t| (std::cmp::Reverse(t.end_ms - t.start_ms), t.start_ms));
            // Always spoken over: still shown, with its longest turn to hear.
            let longest = report
                .turns
                .iter()
                .filter(|t| t.track == *track && t.speaker == *speaker)
                .max_by_key(|t| t.end_ms.saturating_sub(t.start_ms));
            let Some(first) = clean.first().copied().or(longest) else {
                continue;
            };
            let (start_ms, end_ms) = (
                first.start_ms,
                first.end_ms.min(first.start_ms + EXCERPT_MS),
            );
            let mut print: Option<(String, Vec<f32>)> = None;
            for t in clean
                .iter()
                .filter(|t| t.end_ms - t.start_ms >= MIN_SAMPLE_MS)
                .take(PER_CONFIRMATION)
            {
                let row: Option<(String, String)> = stored
                    .query_row([&report.job, &t.id], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?;
                let Some((space, vector)) = row else { continue };
                let space = space_key(&serde_json::from_str(&space)?)?;
                let Some(vector) = unit(serde_json::from_str(&vector)?) else {
                    continue;
                };
                match &mut print {
                    None => print = Some((space, vector)),
                    Some((s, sum)) if *s == space && sum.len() == vector.len() => {
                        sum.iter_mut().zip(&vector).for_each(|(a, b)| *a += b)
                    }
                    Some(_) => {}
                }
            }
            voices.push(UnnamedVoice {
                meeting_id: meeting.into(),
                title: title.into(),
                created_at: created_at.into(),
                job: report.job.clone(),
                track: track.clone(),
                speaker: speaker.clone(),
                speech_ms: *ms,
                start_ms,
                end_ms,
                remove_after,
                print: print.and_then(|(s, v)| Some((s, unit(v)?))),
            });
        }
        Ok(voices)
    }
}
