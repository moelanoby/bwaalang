let steps = 0;
for (let n = 1; n < 1000; n++) {
    let num = n;
    while (num > 1) {
        if (num % 2 === 0) {
            num = num / 2;
        } else {
            num = num * 3 + 1;
        }
        steps++;
    }
}
console.log(steps);
