// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * engine_platter.cpp — The platter controls of the engine (C ABI).
 *
 * The jog bend and the vinyl brake are the two controls of the hand that
 * turns the platter of a deck.  Both of them live in the deck itself; this
 * file only carries them across the C ABI.
 *
 * The functions are realtime-safe: they write one atomic and read one
 * atomic, so they can be called while the audio callback renders.
 */

#include "../include/phairdj_engine.h"

#include "engine_internal.hpp"

PhairdjResult phairdj_engine_set_jog_bend(PhairdjEngine* engine,
                                           uint32_t   deck_index,
                                           float      bend_ratio) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    // The deck clamps the value to the accepted range.
    engine->decks[deck_index]->set_jog_bend(bend_ratio);
    return PhairdjResult_Ok;
}

float phairdj_engine_get_jog_bend(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 1.0f;
    return engine->decks[deck_index]->jog_bend();
}

PhairdjResult phairdj_engine_vinyl_brake(PhairdjEngine* engine,
                                          uint32_t   deck_index,
                                          uint32_t   duration_ms) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;

    // A deck that does not play has nothing to brake: the request would
    // sit in the deck until the next playback and slow it down.
    if (!engine->decks[deck_index]->is_playing()) return PhairdjResult_NotReady;

    if (!engine->decks[deck_index]->start_vinyl_brake(duration_ms)) {
        return PhairdjResult_InvalidArg;
    }
    return PhairdjResult_Ok;
}

int phairdj_engine_is_vinyl_braking(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 0;
    return engine->decks[deck_index]->vinyl_braking() ? 1 : 0;
}
