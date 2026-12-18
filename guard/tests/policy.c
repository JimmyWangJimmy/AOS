#include <assert.h>
#include <stdio.h>
#include "../macos/system/Rules.h"

int main(void) {
    assert(enrolled("/Applications/test/AOSGuardFixture"));
    assert(!enrolled("/Applications/test/AOSGuardFixture-helper"));
    assert(!enrolled(NULL));
    assert(block_open(true, "/user/project/.git/objects/object", false));
    assert(block_open(true, "/user/project/.ENV.local", false));
    assert(block_open(true, "/user/AOS Vault/financial.txt", false));
    assert(block_open(true, "/user/.ssh/config", false));
    assert(block_open(true, "/user/Documents/a.PEM", false));
    assert(block_open(true, "/truncated", true));
    assert(!block_open(false, "/user/.git/HEAD", false));
    assert(!block_open(true, "/user/.github/workflows/run.yml", false));
    assert(!block_open(true, "/user/.environment/example", false));
    assert(block_flow(true, "/bin/AOSGuardFixture", NULL));
    assert(block_flow(true, NULL, "/bin/aosguardfixture"));
    assert(!block_flow(false, "/bin/AOSGuardFixture", NULL));
    assert(!block_flow(true, "/bin/other", NULL));
    puts("16 policy assertions passed (no extension registration)");
}
