use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use async_stream::stream;
use axum::extract::State;
use axum::response::sse::{Event, KeepAlive, Sse};
use tokio::sync::broadcast::error::RecvError;

use crate::state::AppState;

pub async fn events(
    State(state): State<Arc<AppState>>,
) -> Sse<impl futures_core::Stream<Item = std::result::Result<Event, Infallible>>> {
    let mut receiver = state.events.subscribe();
    let stream = stream! {
        yield Ok(Event::default().event("ready").data("connected"));
        loop {
            match receiver.recv().await {
                Ok(payload) => yield Ok(Event::default().event("workspace").data(payload)),
                Err(RecvError::Lagged(_)) => {
                    yield Ok(Event::default().event("workspace").data("{\"type\":\"workspace.lagged\"}"));
                }
                Err(RecvError::Closed) => break,
            }
        }
    };
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(20))
            .text("ping"),
    )
}
