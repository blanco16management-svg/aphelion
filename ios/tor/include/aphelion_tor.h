#pragma once
#include <stdbool.h>
#include <stdint.h>

/// A way in for the private tabs: a SOCKS5 proxy on this iPhone, with a name and a password.
typedef struct { uint16_t port; char name[33]; char secret[33]; void *_Nullable handle; } TorDoor;

/// Starts Tor the first time. `keep` is for what Tor needs next time, `cache` for what it can get again.
bool tor_open(const char *_Nonnull keep, const char *_Nonnull cache, TorDoor *_Nonnull out);
/// Closes the way in and cuts everything that goes through it.
void tor_close(void *_Nonnull handle);
/// 0 not started, 1 connecting, 2 connected, 3 can't connect right now.
uint8_t tor_state(void);
/// Don't wait for the next attempt.
void tor_again(void);
/// Rests while Aphelion is not in front.
void tor_rest(bool rest);
