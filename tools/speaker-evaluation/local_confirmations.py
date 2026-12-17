"""Evaluate the frozen AMI candidate on human-confirmed local speaker groups.

Each meeting is held out in turn. Measure the exact unanimous turn decision
used by recognition.rs, once with the person's other meetings available and
once with that person completely withheld. Print aggregate counts only.
"""
import argparse
import json
import sqlite3
from collections import Counter
from pathlib import Path

import numpy as np


def evaluate(database):
    with sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True) as db:
        library = database.parent.parent / "meetings.db"
        db.execute("ATTACH DATABASE ? AS library", (library.resolve().as_uri() + "?mode=ro",))
        samples = db.execute("""
            SELECT a.meeting_id, a.person_id, a.id, s.space_id, s.vector_json, json_extract(s.provenance_json,'$.audio_sha256')
            FROM voice_sample s JOIN assignment a ON a.id=s.assignment_id
            WHERE s.revoked=0 AND a.state='confirmed'
              AND a.revision=s.assignment_revision AND a.person_id=s.person_id
            ORDER BY a.id, s.id
        """).fetchall()
        results = {}
        for space in sorted({row[3] for row in samples}):
            enrolled = [r for r in samples if r[3] == space]
            matrix = np.asarray([json.loads(r[4]) for r in enrolled], dtype=float)
            matrix /= np.linalg.norm(matrix, axis=1, keepdims=True)
            counts = {'unanimous': Counter(), 'median_score': Counter()}
            for meeting, person, assignment in sorted({r[:3] for r in enrolled}):
                # Use every candidate turn, including those not used for enrollment.
                query = db.execute("""
                    SELECT c.vector_json FROM processed_candidate c
                    JOIN assignment a ON a.id=?
                    JOIN embedding_space e ON e.id=?
                    WHERE json_extract(c.provenance_json,'$.meeting')=a.meeting_id
                      AND a.speaker=c.job_id || ':' || json_extract(c.provenance_json,'$.track') || ':' || c.speaker
                      AND json_extract(c.space_json,'$.model_hash')=e.model_hash
                """, (assignment, space)).fetchall()
                job, track, speaker = db.execute("SELECT speaker FROM assignment WHERE id=?",
                                                  (assignment,)).fetchone()[0].split(':', 2)
                report = db.execute("SELECT result_json FROM library.processing_run WHERE job_id=?", (job,)).fetchone()
                expected = sum(t['track'] == track and t['speaker'] == speaker
                               for t in json.loads(report[0])['turns']) if report and report[0] else 0
                if not query or len(query) != expected:
                    for result in counts.values():
                        result['missing_query'] += 1
                    continue
                probe = np.asarray([json.loads(row[0]) for row in query], dtype=float)
                probe /= np.linalg.norm(probe, axis=1, keepdims=True)
                scores = probe @ matrix.T
                held_hashes = {r[5] for r in enrolled if r[0] == meeting}
                eligible = [i for i,r in enumerate(enrolled) if r[0] != meeting and r[5] not in held_hashes]
                for unknown in (False, True):
                    people = sorted({enrolled[i][1] for i in eligible if not unknown or enrolled[i][1] != person})
                    if not people or (not unknown and person not in people):
                        continue
                    ranked = np.stack([scores[:, [i for i in eligible if enrolled[i][1] == candidate]].max(axis=1)
                                       for candidate in people], axis=1)
                    # Compare a robust cluster-level aggregate with the shipped unanimity rule.
                    for rule, values in [('unanimous', ranked),
                                         ('median_score', np.median(ranked, axis=0, keepdims=True))]:
                        best = values.argmax(axis=1)
                        top = values.max(axis=1)
                        clear = len(people) == 1 or np.all(top - np.sort(values, axis=1)[:, -2] > .20)
                        accepted = np.all(top >= .54) and clear and np.all(best == best[0])
                        if unknown:
                            counts[rule]['unknown_false_accept' if accepted else 'unknown_rejected'] += 1
                        elif accepted:
                            counts[rule]['correct' if people[best[0]] == person else 'wrong_person'] += 1
                        else:
                            counts[rule]['known_abstained'] += 1
            results[space] = {rule: dict(result) for rule, result in counts.items()}
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('profiles', type=Path)
    print(json.dumps(evaluate(parser.parse_args().profiles), indent=2))
