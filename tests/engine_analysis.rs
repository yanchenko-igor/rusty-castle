//! Engine analysis integration acceptance seeds (EN-04).

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::analysis::{Analysis, Score, format_score};
use rusty_castle::application::engine_session::EngineSession;
use rusty_castle::domain::Position;

fn scripted_analysis() -> (&'static str, Vec<&'static str>) {
    (
        "sh",
        vec![
            "-c",
            "while read line; do case \"$line\" in \
             go*) echo 'info depth 5 score cp 20 nodes 1000 time 50 pv e2e4 e7e5'; \
                  echo 'info depth 9 score cp 35 nodes 5000 time 120 pv d2d4 d7d5'; \
                  echo 'bestmove d2d4';; \
             quit) exit 0;; \
             esac; done",
        ],
    )
}

#[test]
fn en04_analysis_collects_deepest_line() {
    let (program, args) = scripted_analysis();
    let mut session = EngineSession::launch(program, &args, Protocol::Uci).expect("launch");
    session
        .request_analysis(&Position::default(), 9)
        .expect("request");

    let mut analysis = Analysis::default();
    let mut finished = false;
    for _ in 0..200 {
        finished = session.poll_analysis(&mut analysis);
        if finished {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(finished, "engine should signal completion");
    assert_eq!(analysis.depth, 9);
    let best = analysis.best().expect("best line");
    assert_eq!(best.score, Score::Centipawns(35));
    assert_eq!(best.moves, ["d2d4", "d7d5"]);
    assert_eq!(analysis.nodes, Some(5000));
    session.shutdown().expect("shutdown");
}

#[test]
fn en04_analysis_score_formats_for_display() {
    let (program, args) = scripted_analysis();
    let mut session = EngineSession::launch(program, &args, Protocol::Uci).expect("launch");
    session
        .request_analysis(&Position::default(), 9)
        .expect("request");

    let mut analysis = Analysis::default();
    for _ in 0..200 {
        if session.poll_analysis(&mut analysis) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    let best = analysis.best().expect("best line");
    assert_eq!(format_score(best.score), "+0.35");
    session.shutdown().expect("shutdown");
}

#[test]
fn en04_analysis_stays_bound_to_its_position() {
    use rusty_castle::application::analysis::ensure_bound;
    let start = Position::default();
    let other = Position::from_fen("7k/8/8/8/8/8/8/K7 w - - 0 1").expect("fen");
    assert!(ensure_bound(&start.fen(), &start.fen()).is_ok());
    assert!(ensure_bound(&start.fen(), &other.fen()).is_err());
}
