let count = 0;
for (let n = 2; n < 10000; n++) {
    let is_prime = true;
    for (let d = 2; d * d <= n; d++) {
        if (n % d === 0) {
            is_prime = false;
            break;
        }
    }
    if (is_prime) count++;
}
console.log(count);
