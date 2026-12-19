# Edifier speaker app (working name)

A desktop app, written in Rust, that sets up the sound of Edifier speakers from a PC. It is not affiliated with Edifier.

## Device

**Speaker**:
An Edifier speaker (or speaker pair) the app controls, identified by its model name (e.g. M60).
_Avoid_: Device (in user-facing text), loa (in code), product

**Speaker Profile**:
What the app knows about one model: how to reach it, how many EQ Bands it has, its Presets, and which Controls it supports.
_Avoid_: Model config, device type

**Unverified Model**:
A model with a Speaker Profile built from community data that has never been tested on a real Speaker.
_Avoid_: Beta device, unsupported device

**Unknown Speaker**:
A Speaker that answers like a ConneX speaker but has no Speaker Profile yet. The app shows what it reads from it and changes nothing.
_Avoid_: Generic device, unsupported speaker

**Speaker Link**:
The app's control connection to a Speaker. A Speaker accepts only one at a time, so while the app holds it the phone app cannot connect. It is separate from the audio connection.
_Avoid_: Connection (alone), pairing, session

**Release**:
The app letting go of the Speaker Link on purpose so another app (e.g. ConneX on a phone) can take it.
_Avoid_: Disconnect, unpair

## Sound

**Preset**:
A named EQ curve built into the Speaker (on the M60: Music, Monitor, Game, Movie, Customized). Exactly one is active.
_Avoid_: Sound mode, EQ mode, profile

**Custom EQ**:
The one user-editable curve stored on the Speaker, heard only while the Customized Preset is active.
_Avoid_: User EQ, manual EQ

**Saved Curve**:
A named set of Band gains the user keeps in the app for one model (e.g. "Night", "Movies"). Choosing it switches the Speaker to the Customized Preset and writes it into the Custom EQ.
_Avoid_: Custom preset, profile, my EQ

**Band**:
One fixed frequency of the Custom EQ whose gain the user can raise or lower within the Speaker's range (on the M60: 6 Bands, -3 to +3 dB in 0.5 dB steps).
_Avoid_: Slider, channel, filter

## Controls

**Input Source**:
Where the Speaker takes sound from: Bluetooth, USB or AUX (more on some models).
_Avoid_: Input mode, source mode

**Smart Light**:
The M60's light that turns on when a hand comes near: how long it stays on and how sensitive it is.
_Avoid_: LED, backlight

## App

**Hotkey**:
A system-wide key combination that works while the app is hidden: one cycles the Preset, one cycles the Input Source. Volume keys stay with the operating system.
_Avoid_: Shortcut (in code), keybinding

**Scene** (later):
A Preset the app applies by itself while a chosen app is in the foreground, then undoes when it leaves. A change the user makes by hand during a Scene wins.
_Avoid_: Profile, rule, automation
