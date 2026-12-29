# World-Ready paragraph composition

Pagenor, Vectnor and Imagenor use the same persisted `worldReady` composer id. English interface labels are independent of document text languages. Complex-script shaping is available in every composer mode. No new font files are bundled.

Pagenor offers World-Ready Paragraph (total fit) and World-Ready Single-line (greedy). Both preserve complete Unicode editing syllables during tracking, desired letter spacing, justification and emergency wrapping, including when font clusters or paint runs subdivide a conjunct. Original source byte ownership and colours remain intact. Existing bidi, language, fallback, digit and kashida controls continue to apply.

The setting is a paragraph attribute: commands, named paragraph styles, undo, native saves and IDML interchange use the existing composer field. This does not claim complete compatibility with proprietary composer algorithms. Tests use original synthetic fonts; font availability still determines script coverage.

Pagenor respects the document’s Glyph Fallback preference. Enable it to mix scripts in a font that lacks their glyphs, or assign fonts covering each script. The composer preserves that preference. Mouse caret hit testing and bidi navigation also use whole editing syllable boundaries while retaining source byte ownership for export and formatting.

P11.94 (29 December 2026): Single Word Justification uses the same syllable boundaries. Before, a justified line with one long word separated conjuncts and vowel signs from their letters.
