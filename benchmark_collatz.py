steps = 0
for n in range(1, 1000):
    num = n
    while num > 1:
        if num % 2 == 0:
            num = num // 2
        else:
            num = num * 3 + 1
        steps += 1
print(steps)
