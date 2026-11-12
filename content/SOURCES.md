# Content sources

## english.txt

The words of the time and word tests. They are the plain lowercase words of the size 10 list
of SCOWL 2020.12.07 by Kevin Atkinson (`final/english-words.10` in
`scowl-2020.12.07.tar.gz`, SHA-256
`5587667caa20c4891390c2d42dbb4d5c4c3f41bee77af1457ece3ba23fb859cc`), from
<https://wordlist.aspell.net/>. Size 10 is the most common English words. The words with an
apostrophe are left out.

SCOWL permits use, copy, change, distribution and sale with its notice. The notice is
`SCOWL-COPYRIGHT`, copied whole from the release and converted to UTF-8.

## quotes.tsv

The passages of the quote test, with their book and author. `scripts/quotes.py` cuts them
from these Project Gutenberg books, read only between the first chapter and the end of the
text:

| Gutenberg number | Book | Author |
|---|---|---|
| 205 | Walden | Henry David Thoreau |
| 1342 | Pride and Prejudice | Jane Austen |
| 74 | The Adventures of Tom Sawyer | Mark Twain |
| 2680 | Meditations, in the translation of Meric Casaubon | Marcus Aurelius |
| 11 | Alice's Adventures in Wonderland | Lewis Carroll |

Each author and translator died more than 100 years ago, so the texts are in the public
domain in the United States and in every country with a term of life plus 70 years. The
Project Gutenberg licence covers only its own header, footer and name, and none of those
are in the file.

Rebuild the file with `just quotes <folder>`, where the folder holds the plain text files of
those books as `pg<number>.txt`.
