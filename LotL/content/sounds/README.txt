Sound effects. The game makes quiet placeholder sounds of its own; a .wav file here with the
same name replaces one (16-bit or float PCM, any rate, mono or stereo).

  <shot id>.wav        your attack, by the shot it fires (shots.json ids): sword-slash,
                       wand-bolt, rifle-round, arrow, pistol-round, great-cleave,
                       crossbow-bolt, ...
  cast-<shot id>.wav   your ability, by the shot it fires: cast-shield-wave, cast-frag-shard,
                       cast-heavy-arrow, cast-pistol-round, cast-soul-spark,
                       cast-crossbow-bolt
  cast-heal.wav        an ability that only heals (the Paladin's Mend)
  attack.wav           any attack with no sound of its own (a weapon whose own projectile
                       has no sound plays its family's usual shot sound first)
  click.wav            a button
  potion.wav           drinking a potion or an elixir (Austin's sip)
  voice/<name>.wav     voice lines (the Voice volume); none yet

Only your own character's attacks make a sound: never other players', residents' or monsters'.
