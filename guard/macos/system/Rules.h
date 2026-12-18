// Narrow pilot policy. Match one explicitly enrolled executable name, never a substring.
// No filenames, payloads or connection targets are written to a log.
#pragma once
#include <stdbool.h>
#include <string.h>
#include <strings.h>

#ifndef AOS_ENROLLED
#define AOS_ENROLLED "AOSGuardFixture"
#endif

static inline bool enrolled(const char *path) {
    if (!path || !*path) return false;
    const char *base = strrchr(path, '/');
    return strcasecmp(base ? base + 1 : path, AOS_ENROLLED) == 0;
}

static inline bool sensitive(const char *path) {
    const char *exact[] = {
        ".git", ".ssh", ".aws", ".gnupg", ".kube", ".azure", "AOS Vault",
        "Keychains", "id_ed25519", "id_rsa", ".netrc", ".npmrc", ".env"
    };
    const char *suffix[] = {".pem", ".p12", ".pfx", ".key", ".kdbx"};
    if (!path || !*path) return true;
    while (*path) {
        const size_t length = strcspn(path, "/");
        for (size_t i = 0; i < sizeof(exact) / sizeof(*exact); i++) {
            if (length == strlen(exact[i]) && !strncasecmp(path, exact[i], length)) return true;
        }
        if (length >= 5 && !strncasecmp(path, ".env.", 5)) return true;
        for (size_t i = 0; i < sizeof(suffix) / sizeof(*suffix); i++) {
            const size_t n = strlen(suffix[i]);
            if (length >= n && !strncasecmp(path + length - n, suffix[i], n)) return true;
        }
        path += length;
        if (*path) path++;
    }
    return false;
}

static inline bool block_open(bool in_scope, const char *target, bool truncated) {
    return in_scope && (truncated || sensitive(target));
}

static inline bool block_flow(bool outbound, const char *app, const char *process) {
    return outbound && (enrolled(app) || enrolled(process));
}
