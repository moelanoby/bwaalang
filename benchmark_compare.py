n = 90
a = 0
b = 1
i = 2

while i <= n:
    temp = a + b
    a = b
    b = temp
    i += 1

print(b)
