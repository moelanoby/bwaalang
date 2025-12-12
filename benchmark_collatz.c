#include <stdio.h>

int main() {
  long long steps = 0;
  for (int n = 1; n < 1000; n++) {
    long long num = n;
    while (num > 1) {
      if (num % 2 == 0) {
        num = num / 2;
      } else {
        num = num * 3 + 1;
      }
      steps++;
    }
  }
  printf("%lld\n", steps);
  return 0;
}
