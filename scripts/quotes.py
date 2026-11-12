"""Cut typing quotes from public domain books of Project Gutenberg.

Usage: uv run --no-project scripts/quotes.py <folder with pg<id>.txt files> > content/quotes.tsv

Each book is read only between its first chapter and its last, so a modern introduction or
an appendix is never quoted under the author's name. A passage is one or more whole sentences
from one paragraph, from 15 to 60 words, in plain ASCII. The seed is fixed, so the same books
give the same file.
"""

import random
import re
import sys
from pathlib import Path

PER_BOOK = 30
MIN_WORDS = 15
MAX_WORDS = 60
SEED = 2287

# (Gutenberg id, title, author, first line of the text, line where the text stops or None)
BOOKS = [
    (205, "Walden", "Henry David Thoreau", r"^Economy$", r"^ON THE DUTY OF CIVIL DISOBEDIENCE$"),
    (1342, "Pride and Prejudice", "Jane Austen", r"^Chapter I\.\]$", None),
    (74, "The Adventures of Tom Sawyer", "Mark Twain", r"^CHAPTER I$", None),
    (2680, "Meditations", "Marcus Aurelius", r"^THE FIRST BOOK$", r"^APPENDIX$"),
    (11, "Alice's Adventures in Wonderland", "Lewis Carroll", r"^CHAPTER I\.$", None),
]

PLAIN = {
    "‘": "'", "’": "'", "“": '"', "”": '"',
    "—": "--", "–": "-", " ": " ",
}
SENTENCE_END = re.compile(r"(?<=[.!?])\s+(?=[\"'A-Z])")


def body(text, start, stop):
    lines = text.replace("\r", "").split("\n")
    begin = next(i for i, line in enumerate(lines) if re.match(start, line))
    end = len(lines)
    if stop:
        end = next(i for i, line in enumerate(lines) if i > begin and re.match(stop, line))
    marker = next((i for i, line in enumerate(lines) if line.startswith("*** END OF")), len(lines))
    return lines[begin:min(end, marker)]


def paragraphs(lines):
    block = []
    for line in lines + [""]:
        if line.strip():
            block.append(line.strip())
        elif block:
            yield " ".join(block)
            block = []


def plain(paragraph):
    for fancy, simple in PLAIN.items():
        paragraph = paragraph.replace(fancy, simple)
    paragraph = re.sub(r"_([^_]+)_", r"\1", paragraph)
    # A section of Meditations starts with its number, which is not part of the quote.
    paragraph = re.sub(r"^[IVXLC]+\. ", "", paragraph)
    return re.sub(r"\s+", " ", paragraph).strip()


def passage(paragraph):
    if "[" in paragraph or not paragraph.isascii() or paragraph.isupper():
        return None
    words = 0
    taken = []
    for sentence in SENTENCE_END.split(paragraph):
        words += len(sentence.split())
        taken.append(sentence)
        if words >= MIN_WORDS:
            break
    text = " ".join(taken)
    if not MIN_WORDS <= words <= MAX_WORDS or text.count('"') % 2 or not text[-1] in ".!?\"'":
        return None
    return text


def main():
    folder = Path(sys.argv[1])
    rng = random.Random(SEED)
    print("title\tauthor\ttext")
    for book, title, author, start, stop in BOOKS:
        text = (folder / f"pg{book}.txt").read_text(encoding="utf-8")
        found = [p for p in (passage(plain(p)) for p in paragraphs(body(text, start, stop))) if p]
        for quote in sorted(rng.sample(range(len(found)), PER_BOOK)):
            print(f"{title}\t{author}\t{found[quote]}")


if __name__ == "__main__":
    main()
