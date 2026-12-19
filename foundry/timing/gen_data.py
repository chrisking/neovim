#!/usr/bin/env python3
"""Write the benchmark inputs utf8.txt and ascii.txt (100k lines each) next to
this script. Deterministic (seed 42), so every run measures the same text."""
import os, random
here = os.path.dirname(os.path.abspath(__file__))
random.seed(42)
words = ['alpha', 'beta', 'gamma', 'ä', 'ö', 'ü', 'ß', '日本語', '漢字', 'かな', 'e\u0301',
         'a\u0300\u0301', '😀', '👍🏽', 'x', 'foo_bar', 'Ünïcödé', 'ﬁ', 'Ǆ', 'ㄱㄴ']
with open(os.path.join(here, 'utf8.txt'), 'w') as f:
    for _ in range(100000):
        f.write(' '.join(random.choice(words) for _ in range(random.randint(5, 15))) + '\n')
with open(os.path.join(here, 'ascii.txt'), 'w') as f:
    for _ in range(100000):
        f.write(' '.join(random.choice(['int', 'foo', 'bar_baz', 'x1', 'return', '(a,', 'b);',
                                        '//', 'value', 'idx'])
                         for _ in range(random.randint(5, 15))) + '\n')
