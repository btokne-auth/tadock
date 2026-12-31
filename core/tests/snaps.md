# What a snap understands

Pretend it is **Thursday, December 24, 2026, 2:15 PM**.

Each box is the text in a screenshot, line by line, the way it looks. An empty line is a new bubble. A line that starts with # is in big letters. Under the box is the reminder TaDock suggests. This list is also the test: the build fails if an answer is different. To teach it something new, add a box.

- "asks" means there's a day but no time, so TaDock asks for the time.
- "no time" means TaDock only suggests a name.
- "gone" means the time in the picture has already passed.

## What it assumes

- In a chat, the newest message wins, because it's at the bottom.
- A time like 2:07 PM with nothing beside it is when a message was sent. Plans are at 2:00 or 2:30.
- "3pm pala" or "Monday na lang" changes the plan above it.
- A line with only a date belongs to the title above it.
- "yesterday", "kahapon" and "Seen 2:05 PM" already happened, so they are never a reminder.

## Chats

```
Team lunch bukas 12nn
sa Ayala ha
```
Team lunch sa Ayala | Fri, Dec 25, 12 PM

```
Pa-send naman ng updated
file, salamat!
```
Pa-send naman ng updated file | no time

```
Hi Pau, pa-submit ng DTR by
Friday 5pm. Thank you!
```
Pa-submit ng DTR | Fri, Dec 25, 5 PM

```
Ana
Good morning po! Meeting po tayo
bukas ng 10am sa Zoom.
2:03 PM
```
Meeting po tayo sa Zoom | Fri, Dec 25, 10 AM

```
Guys, reminder: defense natin sa
January 15, 8:00 AM. Wag malate!
```
Defense natin | Fri, Jan 15, 2027, 8 AM

```
Kita tayo mamayang 6pm?

Sige san

Sa may gate na lang
```
Kita tayo | Thu, Dec 24, 6 PM

```
TODAY 1:32 PM

pakibayaran yung kuryente
```
Pakibayaran yung kuryente | no time

```
Leo
pabili naman ng kape pag dumaan
ka sa 7-Eleven
```
Pabili naman ng kape pag dumaan ka sa 7-Eleven | no time

```
Ana Cruz 2:05 PM
paki-print ng handouts, 20 copies
```
Paki-print ng handouts, 20 copies | no time

```
Good evening class! Quiz tayo
on Monday, 10am. Coverage is
Chapter 3 to 5.
```
Quiz tayo | Mon, Dec 28, 10 AM

```
Pau available ka ba sa Sabado
ng umaga? Practice sana tayo
```
Pau available ka ba | Sat, Dec 26, 9 AM

```
Hello po! Follow up ko lang po
yung requirements, due na po sa
December 29. Thank you po!
```
Follow up ko lang po yung requirements | Tue, Dec 29, asks

```
Today

pabili ng kape
```
Pabili ng kape | no time

```
Tuesday

send ko na lang po yung file

Thursday

ok po thank you
```
Send ko na lang po yung file | no time

```
Yung meeting kahapon, bukas na 3pm
```
Meeting kahapon | Fri, Dec 25, 3 PM

```
Score mo sa quiz 7/10, ulitin
na lang natin
```
Score mo sa quiz 7/10, ulitin na lang natin | no time

```
Balik mo yung libro by 1/5 ha
```
Balik mo yung libro | Tue, Jan 5, 2027, asks

```
Reunion natin sa December 30, 11 AM
sa bahay ni Lola
```
Reunion natin sa bahay ni Lola | Wed, Dec 30, 11 AM

```
Can we move our 1:1 to Monday at 4:30 PM?
```
Can we move our 1:1 | Mon, Dec 28, 4:30 PM

## The day and the time in two places

```
Meeting tayo bukas ha

anong oras?

2pm
```
Meeting tayo | Fri, Dec 25, 2 PM

```
Bukas yung meeting ha

2pm sa Zoom
```
Meeting | Fri, Dec 25, 2 PM

```
Meeting bukas ha

2:07 PM
```
Meeting | Fri, Dec 25, asks

```
Practice sa Sunday

Ok po

3:30pm sa gym
```
Practice | Sun, Dec 27, 3:30 PM

## When the plan changes

```
Meeting bukas 2pm

Ay mali, 3pm pala bukas yung meeting
```
Meeting | Fri, Dec 25, 3 PM

```
Meeting bukas 2pm sa Zoom

Resched natin sir, 4pm na lang
```
Meeting sa Zoom | Fri, Dec 25, 4 PM

```
Lunch tayo Friday 12nn

sa Monday na lang pala
```
Lunch tayo | Mon, Dec 28, 12 PM

```
Meeting bukas 2pm

Saglit lang, may klase pa ako 3pm
```
Meeting | Fri, Dec 25, 2 PM

## Announcements

```
Team lunch
Fri, Dec 25, 12:00 PM
```
Team lunch | Fri, Dec 25, 12 PM

```
SUBMISSION OF NARRATIVE REPORT
Deadline: January 8, 2027, 5:00 PM
```
SUBMISSION OF NARRATIVE REPORT | Fri, Jan 8, 2027, 5 PM

```
Midterm exam schedule
Date: January 11, 2027
Time: 9:00 AM - 12:00 PM
Room: 204
```
Midterm exam schedule | Mon, Jan 11, 2027, 9 AM

```
Midterm exam schedule

Date: January 11, 2027
Time: 9:00 AM - 12:00 PM
Room: 305
Bring your ID and a calculator.
```
Midterm exam schedule | Mon, Jan 11, 2027, 9 AM

```
Date: January 11, 2027
Time: 9:00 AM - 12:00 PM
Room: 305
Bring your ID and a calculator.
```
Bring your ID and a calculator | Mon, Jan 11, 2027, 9 AM

```
# YEAR-END
# PARTY
December 30, 2026 | 6:00 PM
Function Hall, 3rd Floor
```
YEAR-END PARTY | Wed, Dec 30, 6 PM

```
# Introduction to
# Machine Learning

January 15, 2027 | 1:00 PM
Room 204
```
Introduction to Machine Learning | Fri, Jan 15, 2027, 1 PM

```
# Career talk: how to
# prepare for an interview
January 8, 2027, 2:00 PM, Auditorium
```
Career talk: how to prepare for an interview | Fri, Jan 8, 2027, 2 PM

```
CCIS Student Council presents
# Tech
# Week 2027
January 18, 2027
8:00 AM - 5:00 PM
Main lobby
```
Tech Week 2027 | Mon, Jan 18, 2027, 8 AM

```
# Battle of the Bands

December 30, 2026 | 6:00 PM
Function Hall, 3rd Floor
```
Battle of the Bands | Wed, Dec 30, 6 PM

```
EVENTS THIS WEEK

Dec 28, 3:00 PM
Year-end meeting
Room 4
```
Year-end meeting | Mon, Dec 28, 3 PM

```
Reminder: team stand-up every Monday 9am, same link as before.
```
Team stand-up, same link as before | Mon, Dec 28, 9 AM

```
Introduction to Machine Learning January 15, 2027 | 1:00 PM
```
Introduction to Machine Learning | Fri, Jan 15, 2027, 1 PM

```
What: Christmas party
When: December 28, 2026, 6PM
Where: Function Hall
```
Christmas party | Mon, Dec 28, 6 PM

```
General Assembly
Venue: Function Hall
Date: January 5, 2027 (Tuesday)
Time: 1:00 PM
```
General Assembly | Tue, Jan 5, 2027, 1 PM

```
Dear students,

The library will be closed on December 30.
Please return all borrowed books on or before
December 29, 5:00 PM.
```
Return all borrowed books | Tue, Dec 29, 5 PM

```
Your appointment with Dr. Cruz is on
Monday, December 28 at 9:30 a.m.
```
Your appointment with Dr. Cruz | Mon, Dec 28, 9:30 AM

```
Your interview is scheduled for Tuesday,
January 5, 2027 at 10:00 AM (PHT).
Please be online 10 minutes early.
```
Your interview | Tue, Jan 5, 2027, 10 AM

```
Assignment 3: Narrative report
Due Dec 28 at 11:59 PM | 100 points
```
Assignment 3: Narrative report | Mon, Dec 28, 11:59 PM

```
Weekly sync
Mon, Dec 28, 2026 3:00 PM - 4:00 PM
Microsoft Teams meeting
```
Weekly sync | Mon, Dec 28, 3 PM

```
Monday, December 28 · 12:00 - 1:00pm
Lunch with the team
```
Lunch with the team | Mon, Dec 28, 12 PM

```
From: HR Department
Sent: Wednesday, December 23, 2026 2:05 PM
To: Pauline Estira
Subject: Final interview

Please join the call on December 29 at 3:00 PM.
```
Join the call | Tue, Dec 29, 3 PM

```
Topic: Capstone consultation
Time: Dec 28, 2026 03:00 PM Singapore
Join Zoom Meeting
https://zoom.us/j/1234567890
Meeting ID: 123 456 7890
Passcode: abc123
```
Capstone consultation | Mon, Dec 28, 3 PM

```
Meralco bill
Amount due: P2,345.67
Due date: January 4, 2027
```
Meralco bill | Mon, Jan 4, 2027, asks

```
Flight 5J 561 MNL to CEB
Dec 30, 2026 06:15
Terminal 3
```
Flight 5J 561 MNL to CEB | Wed, Dec 30, 6:15 AM

```
PAALALA: Ang deadline ng pagpasa ng
narrative report ay sa Enero 8, 2027,
alas-5 ng hapon.
```
Ang deadline ng pagpasa ng narrative report | Fri, Jan 8, 2027, 5 PM

```
Walang pasok sa December 30 at 31.
Balik tayo sa January 4, 7:30 AM.
```
Balik tayo | Mon, Jan 4, 2027, 7:30 AM

```
IT Department
December 21 at 9:00 AM

CALL FOR VOLUNTEERS
We need 10 people for the open house.
Sign up until January 6, 2027.
```
Sign up | Wed, Jan 6, 2027, asks

```
Task            Owner        Due
Test plan       Ana          Jan 6
Demo video      Pau          Jan 11
```
Demo video | Mon, Jan 11, 2027, asks

```
Order #2412240012
Placed on Dec 21, 2026
Estimated delivery: Dec 27, 2026
Total: P1,249.00
```
Estimated delivery | Sun, Dec 27, asks

```
New app helps students
By Ana Cruz | December 20, 2026

A small desktop widget is getting attention for
how it handles screenshots.
```
A small desktop widget is getting attention for how it handles… | no time

```
Name            Shift        Time
Ana Cruz        Morning      8:00 AM
Leo Santos      Night        8:00 PM
```
Ana Cruz | no time

```
Meralco bill
Amount due          P2,345.67
Due date            January 4, 2027
```
Meralco bill | Mon, Jan 4, 2027, asks

```
Weekly sync
Monday, December 28 · 3:00 - 4:00pm
Google Meet link
meet.google.com/abc-defg-hij
```
Weekly sync | Mon, Dec 28, 3 PM

```
HR Bot   9:00 AM
Reminder: The year-end townhall is on December 29,
2026 at 3:30 PM. See the invite for the link.
```
The year-end townhall | Tue, Dec 29, 3:30 PM

```
Hi all, please submit your timesheets by Friday 5:00 PM
so payroll can process them before the holidays.
```
Submit your timesheets | Fri, Dec 25, 5 PM

## Read a little wrong

A profile picture is often read as an O.

```
     Pau, defense natin sa January
O    15, 8:00 AM. Wag malate!
```
Pau, defense natin | Fri, Jan 15, 2027, 8 AM

```
Meeting tomorrow 3:OO PM
```
Meeting | Fri, Dec 25, 3 PM

```
Lunch bukas l2nn
```
Lunch | Fri, Dec 25, 12 PM

```
Reminder: team stand-up every Monday gam. Same link as last week.
```
Team stand-up | Mon, Dec 28, 9 AM

```
Review bukas gpm, bring your notes
```
Review, bring your notes | Fri, Dec 25, 9 PM

```
Dentist tomorrow g:30 AM
```
Dentist | Fri, Dec 25, 9:30 AM

```
The new pump does 30 gpm
```
The new pump does 30 gpm | no time

```
Pasa report by 5prn today
```
Pasa report | Thu, Dec 24, 5 PM

```
Deadline ng DTR: Dec 2B, 5:0O PM
```
Deadline ng DTR | Mon, Dec 28, 5 PM

## Times that already passed

```
Team lunch
Today, 1:00 PM
```
Team lunch | gone

```
You asked for a refund yesterday at 4:05 PM.
```
You asked for a refund yesterday | no time

```
Timesheets before the break
Payroll, payroll@example.com
Dec 16, 2026, 4:12 PM

Please submit your timesheets by Monday, December 21, 5:00 PM so everyone gets paid on time.
```
Submit your timesheets | gone

```
# YEAR-END PARTY
December 20, 2026 | 6:00 PM
Function Hall, 3rd Floor
```
YEAR-END PARTY | gone

```
Seen by Ana 2 hours ago
```
Seen by Ana 2 hours ago | no time

## Nothing about time

```
# How to pack
# for a long trip

Bring only what you can carry.
Leave room for things you buy.
```
How to pack for a long trip | no time

```
```
Screenshot | no time

```
Total: P1,250.00
```
Total: P1,250.00 | no time

```
ok po
```
Screenshot | no time
