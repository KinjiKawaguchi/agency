//! Windows' speech recognition with its dictation: the recognizer of the system that an app without a package may use.
//! Its dictation is done by Microsoft's online recognition, which the person turns on in the system's settings, so
//! the audio leaves the machine; the app asks the person before it first listens (`Recognizer::sends_audio_away`).
//!
//! Each listening has a thread of its own, which starts the session, waits until it is asked to stop or the session
//! is dropped, and ends it. The recognizer's events come on the system's threads and go straight to the sink.
use crate::{
    Heard, Language, Problem, Recognizer, Session, Sink, problem_of_error, problem_of_status,
};
use std::sync::mpsc;
use windows::{
    Foundation::TypedEventHandler,
    Globalization::Language as SystemLanguage,
    Media::SpeechRecognition::{
        ISpeechRecognitionConstraint, SpeechContinuousRecognitionCompletedEventArgs,
        SpeechContinuousRecognitionResultGeneratedEventArgs, SpeechContinuousRecognitionSession,
        SpeechRecognitionHypothesisGeneratedEventArgs, SpeechRecognitionResultStatus,
        SpeechRecognitionScenario, SpeechRecognitionTopicConstraint, SpeechRecognizer,
    },
    core::{Error, HSTRING, Interface},
};

/// The system's dictation.
pub(crate) struct Dictation;

/// A listening under way: a stop is sent to its thread, and dropping it drops the sender, which cancels the session.
struct Listening(mpsc::Sender<()>);

impl Session for Listening {
    fn stop(&mut self) {
        // A thread that has ended has nothing to stop.
        let _ = self.0.send(());
    }
}

impl Recognizer for Dictation {
    fn listen(&self, language: Language, sink: Sink) -> Box<dyn Session> {
        let (stops, stop) = mpsc::channel();
        std::thread::spawn(move || run(language, &sink, &stop));
        Box::new(Listening(stops))
    }

    fn sends_audio_away(&self) -> bool {
        true
    }
}

fn run(language: Language, sink: &Sink, stop: &mpsc::Receiver<()>) {
    let (recognizer, session) = match start(language, sink) {
        Ok(started) => started,
        Err(problem) => {
            sink(Heard::Ended(Some(problem)));
            return;
        }
    };
    // A stop lets the words being said be finished; a dropped listening throws them away.
    let ending = match stop.recv() {
        Ok(()) => session.StopAsync(),
        Err(_) => session.CancelAsync(),
    };
    // A session that ended by itself (a long pause) refuses to end again; its `Completed` told the end.
    let _ = ending.and_then(|action| action.get());
    let _ = recognizer.Close();
}

fn failed(error: Error) -> Problem {
    problem_of_error(error.code().0)
}

fn start(
    language: Language,
    sink: &Sink,
) -> Result<(SpeechRecognizer, SpeechContinuousRecognitionSession), Problem> {
    // A language whose speech the system does not have cannot make a recognizer.
    let spoken = SystemLanguage::CreateLanguage(&HSTRING::from(language.tag()))
        .map_err(|_| Problem::Language)?;
    let recognizer = SpeechRecognizer::Create(&spoken).map_err(|_| Problem::Language)?;
    let dictation = SpeechRecognitionTopicConstraint::Create(
        SpeechRecognitionScenario::Dictation,
        &HSTRING::from("dictation"),
    )
    .map_err(failed)?;
    recognizer
        .Constraints()
        .map_err(failed)?
        .Append(
            &dictation
                .cast::<ISpeechRecognitionConstraint>()
                .map_err(failed)?,
        )
        .map_err(failed)?;
    let compiled = recognizer
        .CompileConstraintsAsync()
        .and_then(|operation| operation.get())
        .map_err(failed)?;
    let status = compiled.Status().map_err(failed)?;
    if status != SpeechRecognitionResultStatus::Success {
        return Err(problem_of_status(status.0).unwrap_or(Problem::Failed));
    }
    let session = recognizer.ContinuousRecognitionSession().map_err(failed)?;
    let told = sink.clone();
    let finished = TypedEventHandler::<
        SpeechContinuousRecognitionSession,
        SpeechContinuousRecognitionResultGeneratedEventArgs,
    >::new(move |_, args| {
        let result = args.ok()?.Result()?;
        if result.Status()? == SpeechRecognitionResultStatus::Success {
            told(Heard::Finished(result.Text()?.to_string_lossy()));
        }
        Ok(())
    });
    session.ResultGenerated(&finished).map_err(failed)?;
    let told = sink.clone();
    let guessed = TypedEventHandler::<
        SpeechRecognizer,
        SpeechRecognitionHypothesisGeneratedEventArgs,
    >::new(move |_, args| {
        told(Heard::Guess(
            args.ok()?.Hypothesis()?.Text()?.to_string_lossy(),
        ));
        Ok(())
    });
    recognizer.HypothesisGenerated(&guessed).map_err(failed)?;
    let told = sink.clone();
    let ended = TypedEventHandler::<
        SpeechContinuousRecognitionSession,
        SpeechContinuousRecognitionCompletedEventArgs,
    >::new(move |_, args| {
        told(Heard::Ended(problem_of_status(args.ok()?.Status()?.0)));
        Ok(())
    });
    session.Completed(&ended).map_err(failed)?;
    session
        .StartAsync()
        .and_then(|action| action.get())
        .map_err(failed)?;
    Ok((recognizer, session))
}
