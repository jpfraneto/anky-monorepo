# Anky, Continuity, and the Next Internet
Context
This document captures an emerging line of thought about Anky's architecture, authentication model, continuity, identity, and their potential implications beyond the Anky product itself.
The goal is not to claim that Anky invented a new authentication system.
The goal is to understand whether Anky accidentally reveals a deeper primitive that could apply to the broader internet and eventually to the agentic internet.

Initial Observation
Anky does not have traditional account creation.
When the user installs the application:
a cryptographic identity is generated automatically
requests are signed locally
the server verifies signatures
there is no username
there is no password
there is no login flow
there is no identity provider
The user begins writing immediately.
The first interaction is not:
Who are you?
The first interaction is:
Write.
This appears trivial but may indicate a deeper inversion.

Important Correction
Anky does not eliminate identity.
Identity still exists.
The cryptographic keypair is an identity.
The recovery phrase is an identity.
The account address is an identity.
Authentication still exists.
The server still verifies signatures.
The interesting thing is not the removal of identity.
The interesting thing is the repositioning of identity.
Identity becomes infrastructure.
Identity is no longer the center of the experience.

Identity-First vs Continuity-First
Traditional software is generally identity-first.
The sequence looks like:
Identity → Authentication → Activity
The user first establishes who they are.
Only then can they participate.
Anky appears closer to:
Activity → Continuity → Identity
The user immediately enters the activity.
Identity exists underneath as supporting infrastructure.
The activity becomes primary.
The identity becomes secondary.

The Center of Gravity
An important insight emerged:
The center of gravity does not move from identity to activity.
It moves from the system toward the relationship.
Most software organizes itself around accounts.
Accounts become the central organizing primitive.
The account owns:
history
permissions
preferences
relationships
reputation
The system becomes the keeper of continuity.
Anky does something different.
The system intentionally refuses to become the keeper of continuity.
The server forgets.
The model forgets.
The mirror forgets.
The continuity remains with the practitioner.

Continuity Does Not Live Inside Anky
This is one of the most important distinctions.
Most AI systems attempt to preserve continuity by remembering.
Anky does not.
Every interaction is stateless.
The server receives:
the raw .anky
the master prompt
The server reflects.
The server forgets.
No memory accumulates.
No user profile accumulates.
No personal model accumulates.
The continuity exists entirely within:
the user
the local archive
the relationship between the user and the practice
Not within the AI.
Not within the company.
Not within the server.

The Mirror Model
Anky behaves more like a mirror than a memory system.
The mirror reflects.
The mirror does not remember.
The continuity exists in the person standing before it.
This is fundamentally different from the current direction of AI, where systems increasingly become repositories of personal memory.
Most AI products move toward:
the system remembers you.
Anky moves toward:
the system reflects you.
This distinction may become increasingly important.

Identity, Continuity, and Becoming
Another important insight:
Most internet systems answer the question:
Who are you?
through history.
Profiles.
Credentials.
Followers.
Records.
Biographies.
Stored information.
In practice this often becomes:
Who were you?
Anky points toward a different possibility.
Identity is not discovered through historical records.
Identity emerges through continuity.
Identity emerges through becoming.
Not as a noun.
As a process.
Not as a profile.
As a living relationship.
The practice exists to support that process.

Continuity as a Primitive
A possible emerging primitive:
Continuity Attestation
Instead of proving:
Who are you?
A system proves:
Is this the same continuity that was here before?
This distinction becomes more relevant as:
passkeys replace passwords
devices become trusted roots
agents become persistent actors
legal identity becomes less central to many interactions
The important question increasingly becomes:
Is this the same entity?
rather than:
What is this entity's legal identity?

Phones as Continuity Machines
Modern devices increasingly function as continuity attesters.
Secure enclaves.
Passkeys.
Biometrics.
Device attestation.
Behavioral signals.
The device becomes capable of saying:
This is the same human that interacted previously.
Without requiring usernames, passwords, or explicit identity management.
This may represent a broader shift in internet architecture.

Privy and Existing Crypto Infrastructure
Privy solves onboarding.
Privy makes crypto easier.
However, Privy largely accepts existing crypto primitives:
users
wallets
ownership
accounts
It improves the experience around those primitives.
It does not fundamentally replace them.
The deeper question explored here is different:
Can continuity become a more fundamental primitive than identity or ownership?
This remains an open question.

The Agentic Internet
The relevance becomes more obvious when considering agents.
Future agents may not possess:
legal identities
email addresses
social profiles
Yet they will require:
continuity
trust
reputation
persistence
The fundamental question becomes:
Is this the same agent?
Trust, memory, and relationship all emerge from continuity.
This suggests continuity may become increasingly important in agent ecosystems.

Relationship-Centric Systems
A key distinction emerged:
Most internet infrastructure was designed for access control.
Access control requires identity.
Many meaningful human activities are not access control problems.
Examples:
writing
learning
practice
self-inquiry
friendship
creativity
awakening
These are relationship-centric processes.
Their value emerges through continuity rather than identification.
This may explain why identity-centric architectures often feel mismatched to them.

Anky's Deeper Value
The deepest value of Anky may not be:
journaling
AI reflections
privacy
cryptographic identity
The deeper value may be the creation of a place where continuity can occur without being absorbed by the system.
The continuity remains with the practitioner.
The remembering remains with the practitioner.
The becoming remains with the practitioner.
The system supports the relationship.
The system does not own the relationship.

Open Question
A central unresolved question remains:
Is continuity a primitive that can generalize beyond Anky?
Specifically:
Can future applications be designed around continuity-first architectures where:
identity becomes infrastructure
continuity becomes primary
systems attest persistence rather than collecting profiles
users remain the holders of continuity
platforms support relationships rather than owning them
This question remains open and deserves further exploration.

Working Thesis
The current internet is largely organized around identity and ownership.
The emerging agentic internet may increasingly organize around continuity.
Identity answers:
Who are you?
Ownership answers:
What belongs to whom?
Continuity answers:
Is this the same being that was here before?
Anky may represent an early exploration of what software looks like when continuity, rather than identity, becomes the primary concern.
