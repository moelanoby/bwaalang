#include <stdio.h>

int main() {
    unsigned long long n = 90;
    unsigned long long a = 0;
    unsigned long long b = 1;
    unsigned long long temp = 0;
    unsigned long long i = 2;

    while (i <= n) {
        temp = a + b;
        a = b;
        b = temp;
        i++;
    }
    printf("%llu\n", b);
    return 0;
}
