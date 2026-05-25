use crate::domain::tracking::SustainedParticipationSignalSnapshot;
use crate::platform::macos::foreground::WindowInfo;

pub async fn get_sustained_participation_signal(
    _window: &WindowInfo,
) -> SustainedParticipationSignalSnapshot {
    SustainedParticipationSignalSnapshot::default()
}
