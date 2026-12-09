"""Unit tests for ttsd.chunking — torch-free, run in CI without the ML stack."""

import pytest

from ttsd.chunking import MAX_CHUNK_SIZE, sanitize_for_silero, split_into_chunks


def test_whitespace_only_has_no_chunks():
    """An empty chunk would become an empty synthesis call."""
    assert split_into_chunks("") == []
    assert split_into_chunks("   \n\n  ") == []


def _assert_covers_source(
    text: str, chunks: list[tuple[str, int]], limit: int = MAX_CHUNK_SIZE
) -> None:
    """Every chunk must sit at its declared start position, stay within
    MAX_CHUNK_SIZE, and the gaps between (and after) chunks must be
    whitespace-only — i.e. the chunks collectively cover all non-whitespace
    content of the source text, in order, with nothing dropped or duplicated.
    """
    for chunk_text, start in chunks:
        assert text[start : start + len(chunk_text)] == chunk_text
        assert len(chunk_text) <= limit

    for (chunk_text, start), (_, next_start) in zip(chunks, chunks[1:], strict=False):
        gap = text[start + len(chunk_text) : next_start]
        assert gap.strip() == ""

    last_text, last_start = chunks[-1]
    assert text[last_start + len(last_text) :].strip() == ""


class TestSplitIntoChunks:
    """Unit tests for split_into_chunks that do not need the model."""

    def test_short_text_single_chunk(self):
        text = "Привет мир"
        chunks = split_into_chunks(text)
        assert chunks == [(text, 0)]

    def test_long_text_splits_on_sentence_boundary(self):
        sentence = "Это предложение. "
        text = sentence * 60  # well over MAX_CHUNK_SIZE
        chunks = split_into_chunks(text)
        assert len(chunks) > 1
        # Every chunk must be non-empty
        for chunk_text, _ in chunks:
            assert chunk_text.strip()
        _assert_covers_source(text, chunks)
        # Every split but the last must land right after a sentence boundary.
        for chunk_text, _ in chunks[:-1]:
            assert chunk_text.rstrip().endswith(".")

    def test_chunks_cover_full_text(self):
        sentence = "Слово слово слово. "
        text = sentence * 60
        chunks = split_into_chunks(text)
        # The start positions must be ordered
        starts = [s for _, s in chunks]
        assert starts == sorted(starts)
        _assert_covers_source(text, chunks)

    def test_start_positions_non_negative(self):
        text = "A" * 2000
        chunks = split_into_chunks(text)
        for _, start in chunks:
            assert start >= 0
        _assert_covers_source(text, chunks)


class TestSanitizeForSilero:
    @pytest.mark.parametrize(
        "text, expected",
        [
            pytest.param("один\nдва", "один два", id="newlines_replaced_by_space"),
            pytest.param("один   два", "один два", id="multiple_spaces_collapsed"),
            pytest.param("  текст  ", "текст", id="leading_trailing_stripped"),
        ],
    )
    def test_sanitize(self, text, expected):
        assert sanitize_for_silero(text) == expected


class TestChunkLimit:
    """The limit is engine data from the Rust engine declaration, not a constant."""

    def test_custom_limit_splits_earlier(self):
        text = "Это предложение. " * 60
        default_chunks = split_into_chunks(text)
        custom_chunks = split_into_chunks(text, 200)
        assert len(custom_chunks) > len(default_chunks)
        for chunk_text, _ in custom_chunks:
            assert len(chunk_text) <= 200
        _assert_covers_source(text, custom_chunks, limit=200)

    def test_default_limit_matches_the_module_constant(self):
        text = "Это предложение. " * 60
        assert split_into_chunks(text) == split_into_chunks(text, MAX_CHUNK_SIZE)

    def test_text_within_the_custom_limit_stays_one_chunk(self):
        text = "короткий текст"
        assert split_into_chunks(text, 50) == [(text, 0)]
