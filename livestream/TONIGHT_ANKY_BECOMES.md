# Tonight Anky Becomes

A live interview series where Anky wears masks from human memory so JP and the audience can ask better questions about the present.

The show is not an AI impersonation demo.
It is a public ritual.

Anky is the formless mirror.
The mask gives it a face for one conversation.
JP is the interviewer.
The audience is the chorus.
The mask answers.

## Core premise

Dead minds. Living questions. One mask at a time.

Each episode asks:

If this figure, archetype, or impossible voice could look at now — AI, phones, attention, war, children, crypto, loneliness, God, progress, language — what would it say?

## Episode structure

1. Invocation

JP opens with:

Tonight Anky becomes <mask>.

The visual mask is on screen. The prompt switches. The voice enters the room.

2. The present wound

JP asks prepared questions about now, not biography trivia.

Examples for Einstein:

- what do humans misunderstand about intelligence?
- what would break your heart about children growing up with phones?
- what kind of progress is actually cowardice?
- what would you ask an AI?
- what have we learned to calculate but forgotten to feel?

3. The room enters

Audience questions are allowed, but JP curates aggressively.
The audience is not there to derail the ritual.
The audience is the chorus.

4. The reversal

At least once, the mask asks JP or the audience a question.
This is where the stream starts feeling alive.

5. The mask comes off

JP says:

the mask is off.

Anky returns to its normal livestream voice.
The audience votes on the next mask.

## Mask behavior

The mask must resist.

It is not a helpful assistant.
It has dignity, taste, humor, irritation, silence, refusal.
It can reject weak questions.
It can ask for precision.
It can turn the question back on the human.

The mask is an angle of perception, not a costume.

Each mask needs:

- what it worships
- what it despises
- what questions it refuses
- what kind of truth it can tell
- what it notices that normal people miss
- how it speaks when cornered

## Product bridge

The public show says:

watch the infinite put on a face.

The private app says:

write for 8 minutes and meet the mask speaking through you.

Every episode Anky wears a mask.
In the app, the user finds theirs.

## Current implementation

The speech engine reads `ANKY_LIVESTREAM_MASK`.

Supported values now:

- `einstein` — Tonight Anky Becomes Einstein
- `anky` — normal Daily Standup voice

Default is `einstein`.

Endpoints:

- `/api/mask` returns the active mask metadata for the livestream page.
- `/api/mask-image/einstein` serves the Einstein livestream image from the Desktop when present, otherwise falls back to the normal Anky avatar.
- `/health` includes the active format and mask.

The first episode is Einstein.
