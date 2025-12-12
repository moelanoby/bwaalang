#include <stdio.h>

int main() {
  long long sum = 0;
  for (int i = 0; i < 10000; i++) {
    for (int j = 0; j < 1000; j++) {
      sum += 1;
    }
  }
  printf("%lld\n", sum);
  return 0;
}
