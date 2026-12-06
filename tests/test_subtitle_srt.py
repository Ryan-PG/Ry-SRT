"""Run: python -m unittest discover -s tests"""
import os
import sys
import tempfile
import threading
import time
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from subtitle_srt import (SrtStore, SubtitleSettings, TranscriptState, build_subtitles, format_timestamp,
                          render_srt, validate_settings, words_text)

FA = 'سلام این یک آزمون است برای زیرنویس فارسی و باید درست شکسته شود'


def words(text=FA, step=0.5, first=1.0):
    return [{'text': t, 'start': first + i * step, 'end': first + (i + 1) * step - 0.05} for i, t in enumerate(text.split())]


def texts(subtitles):
    return [s.text.replace('\n', ' ') for s in subtitles]


def stamps(subtitles):
    return [(format_timestamp(s.start), format_timestamp(s.end)) for s in subtitles]


class TimestampTests(unittest.TestCase):
    def test_format(self):
        self.assertEqual(format_timestamp(0), '00:00:00,000')
        self.assertEqual(format_timestamp(3661.2345), '01:01:01,234')
        self.assertEqual(format_timestamp(59.9996), '00:01:00,000')
        self.assertEqual(format_timestamp(-3), '00:00:00,000')

    def test_round_trip_shape(self):
        for value in (0, 0.001, 12.34, 3599.999, 3600, 7325.5):
            h, m, s, ms = format_timestamp(value).replace(':', ' ').replace(',', ' ').split()
            self.assertEqual((len(h), len(m), len(s), len(ms)), (2, 2, 2, 3))
            self.assertLess(int(s), 60)


class SegmentationTests(unittest.TestCase):
    def test_timing_and_numbering(self):
        s = build_subtitles(words(), SubtitleSettings(min_words=2, max_words=3, max_chars=200, max_lines=5))
        self.assertEqual([x.index for x in s], list(range(1, len(s) + 1)))
        self.assertEqual((s[0].start, s[0].end), (1.0, 2.45))
        self.assertEqual((s[1].start, s[1].end), (2.5, 3.95))
        self.assertTrue(all(x.end >= x.start for x in s))

    def test_max_words_ceiling(self):
        self.assertEqual([len(t.split()) for t in texts(build_subtitles(words(), SubtitleSettings(min_words=2, max_words=3)))], [3, 3, 3, 3, 1])

    def test_pause_preferred_once_minimum_reached(self):
        ws = words('a b c d e f g h', step=0.4)
        ws[4]['start'], ws[4]['end'] = 9.0, 9.3  # pause before "e"
        s = build_subtitles(ws, SubtitleSettings(min_words=3, max_words=8, pause_gap=0.6, max_chars=200))
        self.assertEqual(texts(s), ['a b c d', 'e f g h'])
        early = words('a b c d e f', step=0.4)
        early[1]['start'] += 3
        # below the minimum the pause is ignored
        self.assertEqual(texts(build_subtitles(early, SubtitleSettings(min_words=3, max_words=8, pause_gap=0.6, max_chars=200))), ['a b c d e f'])

    def test_pause_setting_changes_output(self):
        ws = words('a b c d e f', step=0.4)
        ws[3]['start'] += 1
        base = dict(min_words=3, max_chars=200)
        self.assertEqual(len(build_subtitles(ws, SubtitleSettings(pause_gap=0.6, **base))), 2)
        self.assertEqual(len(build_subtitles(ws, SubtitleSettings(pause_gap=2.0, **base))), 1)

    def test_sentence_end_closes(self):
        s = build_subtitles(words('این یک جمله است. و این جمله بعدی است و ادامه دارد'), SubtitleSettings(min_words=1, max_words=8, max_chars=200))
        self.assertEqual(texts(s)[0], 'این یک جمله است.')

    def test_sentence_end_waits_for_minimum(self):
        s = build_subtitles(words('جمله کوتاه است. بعدی'), SubtitleSettings(min_words=4, max_chars=200))
        self.assertEqual(len(s), 1)

    def test_max_duration(self):
        ws = words('a b c d e f', step=2.0)
        s = build_subtitles(ws, SubtitleSettings(min_words=1, max_words=8, max_duration=5.0, max_chars=200))
        self.assertTrue(all(x.end - x.start <= 5.0 for x in s))
        self.assertEqual([len(t.split()) for t in texts(s)], [2, 2, 2])

    def test_chars_wrap_lines_then_split(self):
        s = build_subtitles(words(), SubtitleSettings(min_words=1, max_words=99, max_duration=99, max_chars=20, max_lines=1))
        self.assertEqual(texts(s), ['سلام این یک آزمون', 'است برای زیرنویس', 'فارسی و باید درست', 'شکسته شود'])
        self.assertTrue(all(len(line) <= 20 for x in s for line in x.lines))
        two = build_subtitles(words(), SubtitleSettings(min_words=1, max_words=99, max_duration=99, max_chars=20, max_lines=2))
        self.assertEqual([x.lines for x in two], [['سلام این یک آزمون', 'است برای زیرنویس'], ['فارسی و باید درست', 'شکسته شود']])
        self.assertTrue(all(len(line) <= 20 for x in two for line in x.lines))

    def test_no_single_word_on_the_last_line(self):
        seen_in_a_real_transcript = 'حالا این اس آرتی‌هایی که اینجا می‌تونیم داشته'
        s = build_subtitles(words(seen_in_a_real_transcript), SubtitleSettings(min_words=1, max_words=99, max_duration=99, max_chars=42, max_lines=2))
        self.assertEqual(len(s), 1)
        first, second = s[0].lines
        self.assertEqual(' '.join((first + ' ' + second).split()), seen_in_a_real_transcript)
        self.assertLessEqual(max(len(first), len(second)), 42)
        self.assertGreater(len(second.split()), 1)
        balanced = build_subtitles(words('aaa bbb ccc'), SubtitleSettings(min_words=1, max_words=99, max_duration=99, max_chars=7, max_lines=2))
        self.assertEqual([x.lines for x in balanced], [['aaa', 'bbb ccc']])
        two_words = build_subtitles(words('aaaaaaaa bbb'), SubtitleSettings(min_words=1, max_words=99, max_duration=99, max_chars=7, max_lines=2))
        self.assertEqual([x.lines for x in two_words], [['aaaaaaaa', 'bbb']])

    def test_long_word_is_never_split(self):
        s = build_subtitles(words('کوتاه ' + 'طولانی' * 10 + ' پایان'), SubtitleSettings(min_words=1, max_chars=10, max_lines=1))
        self.assertEqual(texts(s), ['کوتاه', 'طولانی' * 10, 'پایان'])
        self.assertTrue(all(len(x.lines) == 1 for x in s))

    def test_single_long_unit_gets_own_subtitle(self):
        ws = [{'text': 'slow', 'start': 1.0, 'end': 9.0}, {'text': 'x', 'start': 9.5, 'end': 9.8}]
        s = build_subtitles(ws, SubtitleSettings(min_words=1, max_duration=5.0, max_chars=200))
        self.assertEqual(len(s), 2)

    def test_default_settings_shape(self):
        s = build_subtitles(words(), SubtitleSettings())
        self.assertTrue(all(len(t.split()) <= 8 for t in texts(s)))
        self.assertTrue(all(len(t.split()) >= 4 for t in texts(s)[:-1]))

    def test_persian_and_join(self):
        ws = [{'text': 'سلام', 'start': 0, 'end': 0.5}, {'text': '،', 'start': 0.5, 'end': 0.6, 'join': True},
              {'text': 'دنیا', 'start': 0.7, 'end': 1.2}, {'text': 'خوبی؟', 'start': 1.3, 'end': 1.8}]
        s = build_subtitles(ws, SubtitleSettings(min_words=1, max_chars=200))
        self.assertEqual(texts(s), ['سلام، دنیا خوبی؟'])
        self.assertEqual(s[0].text, words_text(ws).strip())
        joined = words()[:3]
        joined[1]['join'] = True
        s = build_subtitles(joined + words()[3:], SubtitleSettings(min_words=1, max_words=1, max_chars=200))
        # the joined pair is one word: it fills a one-word subtitle alone
        self.assertEqual(texts(s)[:2], ['سلاماین', 'یک'])
        self.assertEqual(words_text(joined), 'سلاماین یک')

    def test_min_equals_max(self):
        s = build_subtitles(words(), SubtitleSettings(min_words=3, max_words=3))
        self.assertEqual([len(t.split()) for t in texts(s)], [3, 3, 3, 3, 1])


class InvalidInputTests(unittest.TestCase):
    def test_settings(self):
        self.assertEqual(validate_settings(SubtitleSettings()), [])
        self.assertTrue(validate_settings(SubtitleSettings(min_words=5, max_words=4)))
        for bad in (dict(min_words=0), dict(max_chars=0), dict(max_lines=1.5), dict(max_duration=-1), dict(pause_gap=float('nan')), dict(max_words='8')):
            self.assertTrue(validate_settings(SubtitleSettings(**bad)), bad)
        self.assertTrue(validate_settings(SubtitleSettings(), 0))
        with self.assertRaises(ValueError):
            build_subtitles(words(), SubtitleSettings(min_words=9, max_words=2))

    def test_bad_times_do_not_crash(self):
        ws = [{'text': 'a', 'start': None, 'end': 'x'}, {'text': 'b'}, {'text': 'c', 'start': float('nan'), 'end': -5},
              {'text': 'd', 'start': True, 'end': 4}, {'text': 'e', 'start': 9, 'end': 3}, 'junk', None, {'text': 5},
              {'text': 'f', 'start': '2', 'end': 3}]
        s = build_subtitles(ws, SubtitleSettings(min_words=1, max_words=1, max_chars=200))
        self.assertEqual(texts(s), ['a', 'b', 'c', 'd', 'e', 'f'])
        self.assertEqual([(x.start, x.end) for x in s], [(0, 0), (0, 0), (0, 0), (0, 4), (9, 9), (9, 9)])
        self.assertEqual(build_subtitles(None, SubtitleSettings()), [])
        self.assertEqual(build_subtitles([1, 'x', {}], SubtitleSettings()), [])

    def test_times_stay_ordered(self):
        ws = [{'text': 'a', 'start': 5, 'end': 6}, {'text': 'b', 'start': 2, 'end': 3}]
        s = build_subtitles(ws, SubtitleSettings(min_words=1, max_words=1, max_chars=200))
        self.assertLessEqual(s[0].start, s[1].start)
        self.assertGreaterEqual(s[1].end, s[1].start)

    def test_newline_tokens_are_boundaries_not_text(self):
        ws = words('a b c d.') + [{'text': '\n', 'start': 4, 'end': 4, 'join': True}] + [{'text': 'e', 'start': 5, 'end': 5.5, 'join': True}, {'text': 'f', 'start': 6, 'end': 6.5}]
        s = build_subtitles(ws, SubtitleSettings(min_words=1, max_chars=200, pause_gap=99))
        self.assertEqual(texts(s), ['a b c d.', 'e f'])


class TranscriptTests(unittest.TestCase):
    def test_partial_never_committed_and_replace_rebuilds(self):
        state = TranscriptState()
        state.apply([{'type': 'partial', 'open': [{'text': 'موقت', 'start': 0, 'end': 1}], 'tail': []}])
        self.assertEqual(state.revision, 0)
        self.assertEqual(build_subtitles(state.committed, SubtitleSettings(min_words=1)), [])
        state.apply([{'type': 'commit', 'words': words('a b c')}, {'type': 'partial', 'open': words('x y'), 'tail': []}])
        self.assertEqual(state.revision, 1)
        self.assertEqual(texts(build_subtitles(state.committed, SubtitleSettings(min_words=1))), ['a b c'])
        state.apply([{'type': 'commit', 'words': words('d e', first=5)}])
        self.assertEqual(len(state.committed), 5)
        state.apply([{'type': 'replace', 'words': words('جایگزین شد', first=7)}])
        self.assertEqual(texts(build_subtitles(state.committed, SubtitleSettings(min_words=1))), ['جایگزین شد'])
        self.assertEqual(state.partial, [])
        state.apply(None)
        state.apply(['x', {'type': 'commit', 'words': None}, {'type': 'replace'}])
        self.assertEqual(state.committed, [])


class StoreTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.folder = Path(self.temp.name)
        self.clock = [100.0]
        self.settings = SubtitleSettings(min_words=1, max_words=2, max_chars=200)

    def tearDown(self):
        self.temp.cleanup()

    def store(self, interval=5.0, settings=None):
        return SrtStore(self.folder, settings or self.settings, interval, now=lambda: self.clock[0])

    def test_no_file_without_subtitles(self):
        store = self.store()
        self.assertFalse(store.update(words('')))
        self.assertIsNone(store.read())
        self.assertEqual(list(self.folder.iterdir()), [])

    def test_incremental_saving(self):
        store = self.store()
        self.assertTrue(store.update(words('a b'), force=False))  # first subtitle is written at once
        self.assertEqual(store.read().decode('utf-8'), '1\n00:00:01,000 --> 00:00:01,950\na b\n\n')
        self.clock[0] += 1
        self.assertFalse(store.update(words('a b c')))  # too soon: kept in memory only
        self.assertFalse(store.update(words('a b c')))  # unchanged
        self.clock[0] += 5
        self.assertTrue(store.update(words('a b c')))
        self.assertIn('2\n00:00:02,000 --> 00:00:02,450\nc\n\n', store.read().decode('utf-8'))
        self.assertTrue(store.update(words('a b c'), force=True))  # identical to what is on disk
        self.assertTrue(store.update(words('a b c d'), force=True))
        self.assertEqual(store.subtitles[-1].text, 'c d')

    def test_settings_affect_file(self):
        a = SrtStore(self.folder, SubtitleSettings(min_words=1, max_words=1, max_chars=200), 5, now=lambda: 0)
        b = SrtStore(self.folder, SubtitleSettings(min_words=1, max_words=3, max_chars=200), 5, now=lambda: 0)
        a.update(words('a b c'), True)
        b.update(words('a b c'), True)
        self.assertNotEqual(a.path, b.path)
        self.assertEqual(a.read().decode('utf-8').count(' --> '), 3)
        self.assertEqual(b.read().decode('utf-8').count(' --> '), 1)

    def test_atomic_and_unique(self):
        store = self.store()
        store.update(words('a'), True)
        self.assertEqual([p.name for p in self.folder.iterdir()], [store.path.name])
        self.assertNotIn(b'\r', store.read())
        other = self.store()
        other.update(words('a'), True)
        self.assertEqual(len(list(self.folder.iterdir())), 2)

    def test_deferred_update_is_written_when_forced(self):
        # words that arrived between two intervals must reach the file when the recording is finalized
        store = self.store()
        self.assertTrue(store.update(words('a b')))
        self.assertFalse(store.update(words('a b c')))  # deferred by the interval
        self.assertNotIn('c', store.read().decode('utf-8'))
        self.assertTrue(store.update(words('a b c'), force=True))
        self.assertIn('c', store.read().decode('utf-8'))
        self.assertTrue(store.update(words('a b c'), force=True))  # nothing new: the file is still current
        self.assertFalse(store.update(words('')))

    def test_bad_interval(self):
        with self.assertRaises(ValueError):
            self.store(interval=0)

    def test_refused_rename_is_retried(self):
        import subtitle_srt
        store, sleeps, real = self.store(), [], os.replace
        refusals = []

        def flaky(source, target):
            refusals.append(1)
            if len(refusals) < 4:
                raise PermissionError('The process cannot access the file')
            real(source, target)

        with unittest.mock.patch.object(subtitle_srt.os, 'replace', flaky), unittest.mock.patch.object(subtitle_srt.time, 'sleep', sleeps.append):
            self.assertTrue(store.update(words('a b'), True))
        self.assertEqual((len(refusals), sleeps), (4, [0.05, 0.1, 0.15]))
        self.assertEqual(store.error, '')

    def test_rename_gives_up_and_keeps_the_old_file(self):
        import subtitle_srt
        store, sleeps = self.store(), []
        store.update(words('a'), True)
        before = store.read()

        def refused(source, target):
            raise PermissionError('locked')

        with unittest.mock.patch.object(subtitle_srt.os, 'replace', refused), unittest.mock.patch.object(subtitle_srt.time, 'sleep', sleeps.append):
            self.assertFalse(store.update(words('a b c'), True))
        self.assertEqual(len(sleeps), 5)
        self.assertIn('could not be saved', store.error)
        self.assertEqual(store.read(), before)
        self.assertEqual([p.name for p in self.folder.iterdir()], [store.path.name])
        self.assertTrue(store.update(words('a b c'), True))
        self.assertEqual(store.error, '')

    def test_reader_never_breaks_a_write(self):
        # Windows refuses to replace a file that is open elsewhere: read() and update() share one lock
        store, stop, failures = self.store(), threading.Event(), []
        store.update(words('first'), True)

        def reader():
            while not stop.is_set():
                if store.read() is None:
                    failures.append('read during write returned nothing')
                time.sleep(0.0005)

        thread = threading.Thread(target=reader)
        thread.start()
        for n in range(1, 121):
            self.assertTrue(store.update(words(' '.join('w%d' % i for i in range(n))), True))
        stop.set()
        thread.join()
        self.assertEqual((failures, store.error), ([], ''))
        self.assertIn('w119', store.read().decode('utf-8'))


class RenderTests(unittest.TestCase):
    def test_srt_is_parseable(self):
        content = render_srt(build_subtitles(words('a b c d e f g h'), SubtitleSettings(min_words=1, max_words=2, max_chars=200)))
        blocks = content.rstrip('\n').split('\n\n')
        self.assertEqual([b.split('\n')[0] for b in blocks], ['1', '2', '3', '4'])
        for block in blocks:
            number, timing, text = block.split('\n')
            start, end = timing.split(' --> ')
            self.assertRegex(start, r'^\d{2}:\d{2}:\d{2},\d{3}$')
            self.assertRegex(end, r'^\d{2}:\d{2}:\d{2},\d{3}$')
            self.assertTrue(text)
        self.assertEqual(stamps(build_subtitles(words('a b'), SubtitleSettings(min_words=1)))[0], ('00:00:01,000', '00:00:01,950'))


if __name__ == '__main__':
    unittest.main()
