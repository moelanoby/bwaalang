#include <stdio.h>

int main() {
  int count = 0;
  for (int n = 2; n < 10000; n++) {
    int is_prime = 1;
    for (int d = 2; d * d <= n; d++) {
      if (n % d == 0) {
        is_prime = 0;
        break;
      }
    }
    if (is_prime)
      count++;
  }
  printf("%d\n", count);
  return 0;
}
