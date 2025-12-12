const sum = (() => {
    let sum = 0;
    for (let i = 0; i < 10000; i++) {
        for (let j = 0; j < 1000; j++) {
            sum += 1;
        }
    }
    return sum;
})();
console.log(sum);
