# What TaDock understands

Pretend it is **Thursday, December 24, 2026, 2:15 PM**.

This list is also the test. Each row is typed into TaDock, and the build fails if the answer is different. To teach it something new, add a row.

- "asks" means no time was typed, so TaDock asks for one.
- "gone" means the time has already passed, so TaDock says so.

## What it assumes

| You say | It means |
|---|---|
| umaga, morning | 9 AM |
| tanghali, noon | 12 PM |
| hapon, afternoon | 3 PM |
| evening | 7 PM |
| gabi, night, tonight | 8 PM |
| madaling araw | 5 AM |
| EOD, end of day | 5 PM |
| a number without AM or PM | 1 to 6 and 12 are PM, 7 to 11 are AM |
| a time that's already gone today, without a day | tomorrow |
| next friday, sa susunod na biyernes | Friday of next week, not the coming one |
| next week, sa susunod na linggo | 7 days from today |
| katapusan, end of the month | the last day of the month |
| 3-5pm, dec 28-30 | the start, and the name keeps the whole range |
| "text in quotes" | never read as a time |

## Everyday

| You type | Name | When | Repeats |
|---|---|---|---|
| pasa report bukas 3pm | Pasa report | Fri, Dec 25, 3 PM | |
| buy groceries | Buy groceries | asks | |
| call the supplier 4pm | Call the supplier | Thu, Dec 24, 4 PM | |
| call the supplier 9am | Call the supplier | Fri, Dec 25, 9 AM | |
| team lunch sa Ayala bukas 12nn | Team lunch sa Ayala | Fri, Dec 25, 12 PM | |
| 3pm | Reminder | Thu, Dec 24, 3 PM | |
| bukas 9am meeting with Ana | Meeting with Ana | Fri, Dec 25, 9 AM | |
| remind me to call mama tomorrow at 7pm | Call mama | Fri, Dec 25, 7 PM | |
| Reminder: submit form friday 10am | Submit form | Fri, Dec 25, 10 AM | |
| paalala bayad kuryente bukas 8am | Bayad kuryente | Fri, Dec 25, 8 AM | |
| ipaalala mo magsaing mamaya 5pm | Magsaing | Thu, Dec 24, 5 PM | |
| wag kalimutan ang ID bukas 7am | ID | Fri, Dec 25, 7 AM | |
| Send the file to HR by friday 5pm | Send the file to HR | Fri, Dec 25, 5 PM | |
| prepare slides for tomorrow 8:30am | Prepare slides | Fri, Dec 25, 8:30 AM | |
| Meeting, bukas, 2pm | Meeting | Fri, Dec 25, 2 PM | |
| lunch @ 12:30pm tomorrow | Lunch | Fri, Dec 25, 12:30 PM | |
| meeting, dec 28, 3pm, room 5 | Meeting, room 5 | Mon, Dec 28, 3 PM | |
| reunion sa dec 30, 11am sa bahay ni lola | Reunion sa bahay ni lola | Wed, Dec 30, 11 AM | |

## Times

| You type | Name | When | Repeats |
|---|---|---|---|
| gym 6:30 PM | Gym | Thu, Dec 24, 6:30 PM | |
| gym 6:30 p.m. | Gym | Thu, Dec 24, 6:30 PM | |
| gym 7 p.m. bukas | Gym | Fri, Dec 25, 7 PM | |
| gym 18:30 | Gym | Thu, Dec 24, 6:30 PM | |
| gym 3:30 | Gym | Thu, Dec 24, 3:30 PM | |
| gym 9:30 | Gym | Fri, Dec 25, 9:30 AM | |
| formation 0600H bukas | Formation | Fri, Dec 25, 6 AM | |
| call at 5 | Call | Thu, Dec 24, 5 PM | |
| call at 5 tomorrow | Call | Fri, Dec 25, 5 PM | |
| call at 9 today | Call | Thu, Dec 24, 9 PM | |
| call bukas 3 | Call | Fri, Dec 25, 3 PM | |
| call 3 o'clock bukas | Call | Fri, Dec 25, 3 PM | |
| lunch at noon tomorrow | Lunch | Fri, Dec 25, 12 PM | |
| launch 12 midnight | Launch | Fri, Dec 25, 12 AM | |
| launch tonight 12mn | Launch | Fri, Dec 25, 12 AM | |
| send report by end of day | Send report | Thu, Dec 24, 5 PM | |
| send report EOD bukas | Send report | Fri, Dec 25, 5 PM | |
| meeting 3-5pm bukas | Meeting 3-5pm | Fri, Dec 25, 3 PM | |
| workshop 10am to 12nn bukas | Workshop 10am to 12nn | Fri, Dec 25, 10 AM | |
| review 11-1pm bukas | Review 11-1pm | Fri, Dec 25, 11 AM | |

## Times in words

| You type | Name | When | Repeats |
|---|---|---|---|
| yo 2day eight pm | Yo | Thu, Dec 24, 8 PM | |
| call Ana eight pm | Call Ana | Thu, Dec 24, 8 PM | |
| meeting at nine tomorrow | Meeting | Fri, Dec 25, 9 AM | |
| meeting eight thirty am bukas | Meeting | Fri, Dec 25, 8:30 AM | |
| meeting eight thirty bukas | Meeting | Fri, Dec 25, 8:30 AM | |
| sundo four forty-five pm | Sundo | Thu, Dec 24, 4:45 PM | |
| sundo two oh five pm bukas | Sundo | Fri, Dec 25, 2:05 PM | |
| dinner half past seven pm | Dinner | Thu, Dec 24, 7:30 PM | |
| dinner quarter to 8 pm | Dinner | Thu, Dec 24, 7:45 PM | |
| lunch twelve nn bukas | Lunch | Fri, Dec 25, 12 PM | |
| lunch twelve noon bukas | Lunch | Fri, Dec 25, 12 PM | |
| inom gamot eight ng gabi | Inom gamot | Thu, Dec 24, 8 PM | |
| gym six o'clock | Gym | Thu, Dec 24, 6 PM | |
| twelve thirty lunch bukas | Lunch | Fri, Dec 25, 12:30 PM | |
| class ten to twelve pm bukas | Class ten to twelve pm | Fri, Dec 25, 10 AM | |
| meeting two or three pm bukas | Meeting two or three pm | Fri, Dec 25, 2 PM | |
| gising alas five ng umaga | Gising | Fri, Dec 25, 5 AM | |
| finish the slides by five | Finish the slides | Thu, Dec 24, 5 PM | |
| check the files one by one | Check the files one by one | asks | |
| buy ice at seven eleven | Buy ice at seven eleven | asks | |
| read chapter five bukas | Read chapter five | asks for Fri, Dec 25 | |
| meet at two hands cafe 5pm | Meet at two hands cafe | Thu, Dec 24, 5 PM | |
| book a table for eight friday 7pm | Book a table for eight | Fri, Dec 25, 7 PM | |
| invite ten to twelve people by 5pm | Invite ten to twelve people | Thu, Dec 24, 5 PM | |
| two reports bukas | Two reports | asks for Fri, Dec 25 | |

## Text-speak

| You type | Name | When | Repeats |
|---|---|---|---|
| pasa report 2day 5pm | Pasa report | Thu, Dec 24, 5 PM | |
| pasa report 2moro 9am | Pasa report | Fri, Dec 25, 9 AM | |
| gym 2nyt | Gym | Thu, Dec 24, 8 PM | |
| kita tayo bkas 3pm | Kita tayo | Fri, Dec 25, 3 PM | |
| call Leo tmw 10am | Call Leo | Fri, Dec 25, 10 AM | |
| dinner tonyt 7 | Dinner | Thu, Dec 24, 7 PM | |
| kain mmya 6pm | Kain | Thu, Dec 24, 6 PM | |
| plan the 2day trip friday 9am | Plan the 2day trip | Fri, Dec 25, 9 AM | |
| laro lethal 2dey | Laro lethal | asks for Thu, Dec 24 | |
| laro lethal 2dey 9pm | Laro lethal | Thu, Dec 24, 9 PM | |
| pasa report todayyy 5pm | Pasa report | Thu, Dec 24, 5 PM | |
| gym bukass 6am | Gym | Fri, Dec 25, 6 AM | |
| call Ana 2morooow 9am | Call Ana | Fri, Dec 25, 9 AM | |
| movie fridayyy 8pm | Movie | Fri, Dec 25, 8 PM | |
| bayad SSS bukas 9am | Bayad SSS | Fri, Dec 25, 9 AM | |
| call the three suppliers bukas 9am | Call the three suppliers | Fri, Dec 25, 9 AM | |
| same link as before bukas 9am | Same link as before | Fri, Dec 25, 9 AM | |

## Filipino times

| You type | Name | When | Repeats |
|---|---|---|---|
| meeting alas tres | Meeting | Thu, Dec 24, 3 PM | |
| meeting alas-tres ng hapon bukas | Meeting | Fri, Dec 25, 3 PM | |
| gising alas singko ng umaga | Gising | Fri, Dec 25, 5 AM | |
| sundo ala una ng hapon bukas | Sundo | Fri, Dec 25, 1 PM | |
| tulog alas-10 ng gabi | Tulog | Thu, Dec 24, 10 PM | |
| merienda alas tres y medya | Merienda | Thu, Dec 24, 3:30 PM | |
| merienda alas-kuwatro imedya bukas | Merienda | Fri, Dec 25, 4:30 PM | |
| sundo alas dos kwarenta y singko bukas | Sundo | Fri, Dec 25, 2:45 PM | |
| lunch alas dose ng tanghali bukas | Lunch | Fri, Dec 25, 12 PM | |
| simba 7 ng umaga bukas | Simba | Fri, Dec 25, 7 AM | |
| flight 1 ng madaling araw bukas | Flight | Fri, Dec 25, 1 AM | |
| noche buena 12 ng gabi | Noche buena | Fri, Dec 25, 12 AM | |
| laba bukas ng umaga | Laba | Fri, Dec 25, 9 AM | |
| laba bukas ng gabi 8 | Laba | Fri, Dec 25, 8 PM | |
| inom gamot mamayang gabi | Inom gamot | Thu, Dec 24, 8 PM | |
| inom gamot mamayang 9pm | Inom gamot | Thu, Dec 24, 9 PM | |
| tawag kay lola mamaya | Tawag kay lola | asks for Thu, Dec 24 | |

## Parts of the day

| You type | Name | When | Repeats |
|---|---|---|---|
| water the plants tomorrow morning | Water the plants | Fri, Dec 25, 9 AM | |
| water the plants tonight | Water the plants | Thu, Dec 24, 8 PM | |
| water the plants tonight at 9 | Water the plants | Thu, Dec 24, 9 PM | |
| water the plants this afternoon | Water the plants | Thu, Dec 24, 3 PM | |
| movie friday night | Movie | Fri, Dec 25, 8 PM | |
| movie saturday evening 7:30 | Movie | Sat, Dec 26, 7:30 PM | |
| call Ana in the morning | Call Ana | Fri, Dec 25, 9 AM | |
| inom gamot sa gabi | Inom gamot | Thu, Dec 24, 8 PM | |

## Days

| You type | Name | When | Repeats |
|---|---|---|---|
| bayad renta sa lunes 10am | Bayad renta | Mon, Dec 28, 10 AM | |
| bayad renta lunes 10am | Bayad renta | Mon, Dec 28, 10 AM | |
| dentist sa makalawa 10am | Dentist | Sat, Dec 26, 10 AM | |
| dentist day after tomorrow 10am | Dentist | Sat, Dec 26, 10 AM | |
| report thursday 5pm | Report | Thu, Dec 24, 5 PM | |
| report thursday 9am | Report | Thu, Dec 31, 9 AM | |
| report this friday 5pm | Report | Fri, Dec 25, 5 PM | |
| report next friday 5pm | Report | Fri, Jan 1, 2027, 5 PM | |
| report sa susunod na biyernes 5pm | Report | Fri, Jan 1, 2027, 5 PM | |
| report ngayong biyernes 5pm | Report | Fri, Dec 25, 5 PM | |
| laba sat 9am | Laba | Sat, Dec 26, 9 AM | |
| laba 9am sun | Laba | Sun, Dec 27, 9 AM | |
| simba sa linggo 7am | Simba | Sun, Dec 27, 7 AM | |
| simba Linggo 7am | Simba | Sun, Dec 27, 7 AM | |
| laro sabado ng hapon | Laro | Sat, Dec 26, 3 PM | |
| review next week | Review | asks for Thu, Dec 31 | |
| review sa susunod na linggo 9am | Review | Thu, Dec 31, 9 AM | |
| beach this weekend 6am | Beach | Sat, Dec 26, 6 AM | |
| renew plan next month 9am | Renew plan | Sun, Jan 24, 2027, 9 AM | |
| pasa report tom 3pm | Pasa report | Fri, Dec 25, 3 PM | |

## Dates

| You type | Name | When | Repeats |
|---|---|---|---|
| kick-off dec 28 9am | Kick-off | Mon, Dec 28, 9 AM | |
| kick-off December 28, 9 AM | Kick-off | Mon, Dec 28, 9 AM | |
| kick-off dec. 28th at 9am | Kick-off | Mon, Dec 28, 9 AM | |
| kick-off 28 dec 9am | Kick-off | Mon, Dec 28, 9 AM | |
| kick-off monday dec 28 9am | Kick-off | Mon, Dec 28, 9 AM | |
| kick-off 12/28 9am | Kick-off | Mon, Dec 28, 9 AM | |
| kick-off 12/28/2026 9am | Kick-off | Mon, Dec 28, 9 AM | |
| kick-off 2026-12-28 9am | Kick-off | Mon, Dec 28, 9 AM | |
| kick-off sa ika-28 ng Disyembre 9am | Kick-off | Mon, Dec 28, 9 AM | |
| pasko disyembre 25 7am | Pasko | Fri, Dec 25, 7 AM | |
| birthday ni Ana jan 5 9am | Birthday ni Ana | Tue, Jan 5, 2027, 9 AM | |
| birthday ni Ana jan 5 | Birthday ni Ana | asks for Tue, Jan 5, 2027 | |
| expo mar 3, 2027 1pm | Expo | Wed, Mar 3, 2027, 1 PM | |
| trip dec 28-30 5am | Trip dec 28-30 | Mon, Dec 28, 5 AM | |
| election may 10 7am | Election | Mon, May 10, 2027, 7 AM | |
| pay bills on the 28th 9am | Pay bills | Mon, Dec 28, 9 AM | |
| pay bills on the 5th 9am | Pay bills | Tue, Jan 5, 2027, 9 AM | |
| bayad renta katapusan 9am | Bayad renta | Thu, Dec 31, 9 AM | |
| bayad renta a-kinse 9am | Bayad renta | Fri, Jan 15, 2027, 9 AM | |

## From now

| You type | Name | When | Repeats |
|---|---|---|---|
| check the oven in 20 min | Check the oven | Thu, Dec 24, 2:35 PM | |
| check the oven in 20 mins | Check the oven | Thu, Dec 24, 2:35 PM | |
| check the oven after 1 hr 30 min | Check the oven | Thu, Dec 24, 3:45 PM | |
| check the oven in 1h30m | Check the oven | Thu, Dec 24, 3:45 PM | |
| check the oven in 1.5 hours | Check the oven | Thu, Dec 24, 3:45 PM | |
| check the oven in half an hour | Check the oven | Thu, Dec 24, 2:45 PM | |
| check the oven in an hour | Check the oven | Thu, Dec 24, 3:15 PM | |
| check the oven 20 minutes from now | Check the oven | Thu, Dec 24, 2:35 PM | |
| tingnan ang kanin pagkatapos ng 20 minuto | Tingnan ang kanin | Thu, Dec 24, 2:35 PM | |
| tawag ulit after isang oras | Tawag ulit | Thu, Dec 24, 3:15 PM | |
| tawag ulit pagkatapos ng kalahating oras | Tawag ulit | Thu, Dec 24, 2:45 PM | |
| tawag ulit after 12 hours | Tawag ulit | Fri, Dec 25, 2:15 AM | |
| follow up in 3 days 9am | Follow up | Sun, Dec 27, 9 AM | |
| follow up in 2 weeks | Follow up | asks for Thu, Jan 7, 2027 | |
| follow up pagkatapos ng dalawang araw 9am | Follow up | Sat, Dec 26, 9 AM | |

## Repeats

| You type | Name | When | Repeats |
|---|---|---|---|
| timesheet every friday 5pm | Timesheet | Fri, Dec 25, 5 PM | Every Fri |
| timesheet fridays 5pm | Timesheet | Fri, Dec 25, 5 PM | Every Fri |
| timesheet every thursday 5pm | Timesheet | Thu, Dec 24, 5 PM | Every Thu |
| inom ng gamot araw-araw 9am | Inom ng gamot | Fri, Dec 25, 9 AM | Every day |
| inom ng gamot araw araw 9pm | Inom ng gamot | Thu, Dec 24, 9 PM | Every day |
| inom ng gamot tuwing gabi | Inom ng gamot | Thu, Dec 24, 8 PM | Every day |
| inom ng gamot gabi-gabi 10pm | Inom ng gamot | Thu, Dec 24, 10 PM | Every day |
| vitamins everyday 8am | Vitamins | Fri, Dec 25, 8 AM | Every day |
| vitamins every morning | Vitamins | Fri, Dec 25, 9 AM | Every day |
| vitamins every morning at 7 | Vitamins | Fri, Dec 25, 7 AM | Every day |
| standup weekdays 9:30am | Standup | Fri, Dec 25, 9:30 AM | Weekdays |
| standup monday to friday 9:30am | Standup | Fri, Dec 25, 9:30 AM | Weekdays |
| standup mon-fri 9:30am | Standup | Fri, Dec 25, 9:30 AM | Weekdays |
| standup lunes hanggang biyernes 9:30am | Standup | Fri, Dec 25, 9:30 AM | Weekdays |
| simba tuwing linggo 7am | Simba | Sun, Dec 27, 7 AM | Every Sun |
| call mama kada sabado 10am | Call mama | Sat, Dec 26, 10 AM | Every Sat |
| report weekly 4pm | Report | Thu, Dec 24, 4 PM | Every Thu |
| report linggo-linggo 4pm | Report | Thu, Dec 24, 4 PM | Every Thu |
| rent every month dec 28 8am | Rent | Mon, Dec 28, 8 AM | Every 28th |
| rent every 25th 8am | Rent | Fri, Dec 25, 8 AM | Every 25th |
| rent every 5th of the month 8am | Rent | Tue, Jan 5, 2027, 8 AM | Every 5th |
| rent every 24th 8am | Rent | Sun, Jan 24, 2027, 8 AM | Every 24th |
| bayad renta buwan-buwan katapusan 9am | Bayad renta | Thu, Dec 31, 9 AM | Every 31st |
| bayad renta tuwing katapusan 9am | Bayad renta | Thu, Dec 31, 9 AM | Every 31st |
| sweldo tuwing kinse 9am | Sweldo | Fri, Jan 15, 2027, 9 AM | Every 15th |

## Already gone

| You type | Name | When | Repeats |
|---|---|---|---|
| lunch today 12pm | Lunch | gone Thu, Dec 24, 12 PM | |
| lunch ngayong umaga | Lunch | gone Thu, Dec 24, 9 AM | |
| expo dec 1 2026 9am | Expo | gone Tue, Dec 1, 9 AM | |

## Not a time

| You type | Name | When | Repeats |
|---|---|---|---|
| buy everyday soap 4pm | Buy everyday soap | Thu, Dec 24, 4 PM | |
| buy sun block 4pm | Buy sun block | Thu, Dec 24, 4 PM | |
| may 5 tao sa meeting | May 5 tao sa meeting | asks | |
| buy 1/2 kilo sugar 4pm | Buy 1/2 kilo sugar | Thu, Dec 24, 4 PM | |
| call Tom 4pm | Call Tom | Thu, Dec 24, 4 PM | |
| buy 3 eggs | Buy 3 eggs | asks | |
| pay 1,500 to Ana 4pm | Pay 1,500 to Ana | Thu, Dec 24, 4 PM | |
| read chapter 7 bukas 8pm | Read chapter 7 | Fri, Dec 25, 8 PM | |
| watch "Tomorrow" 9pm | Watch "Tomorrow" | Thu, Dec 24, 9 PM | |
| plan for the 28th birthday 4pm | Plan for the 28th birthday | Thu, Dec 24, 4 PM | |
| rest for isang linggo | Rest for isang linggo | asks | |
| write good morning message 4pm | Write good morning message | Thu, Dec 24, 4 PM | |
| meet at 3 branches bukas 9am | Meet at 3 branches | Fri, Dec 25, 9 AM | |
| room 204 check 4pm | Room 204 check | Thu, Dec 24, 4 PM | |

## More from real life

| You type | Name | When | Repeats |
|---|---|---|---|
| OJT bukas 8am-5pm | OJT 8am-5pm | Fri, Dec 25, 8 AM | |
| zoom call w/ client 2:30pm | Zoom call w/ client | Thu, Dec 24, 2:30 PM | |
| deadline: jan 3 11:59pm | Deadline | Sun, Jan 3, 2027, 11:59 PM | |
| submit requirements before dec 29 5pm | Submit requirements | Tue, Dec 29, 5 PM | |
| submit report by EOD friday | Submit report | Fri, Dec 25, 5 PM | |
| bday ni mama sa dec 30 7am | Bday ni mama | Wed, Dec 30, 7 AM | |
| sunduin si Ana mamayang hapon 4 | Sunduin si Ana | Thu, Dec 24, 4 PM | |
| meeting bandang 3pm bukas | Meeting | Fri, Dec 25, 3 PM | |
| meeting bukas ng 3pm | Meeting | Fri, Dec 25, 3 PM | |
| load PLDT 1499 bukas 9am | Load PLDT 1499 | Fri, Dec 25, 9 AM | |
| bili ng 2kg rice 5pm | Bili ng 2kg rice | Thu, Dec 24, 5 PM | |
| text 09171234567 at 4pm | Text 09171234567 | Thu, Dec 24, 4 PM | |
| COVID-19 test dec 28 9am | COVID-19 test | Mon, Dec 28, 9 AM | |
| fix bug #12 at 4pm | Fix bug #12 | Thu, Dec 24, 4 PM | |
| exam sa room 201 bukas 1pm | Exam sa room 201 | Fri, Dec 25, 1 PM | |
| iPhone repair bukas 10am | iPhone repair | Fri, Dec 25, 10 AM | |
| check-in sa hotel sat 2pm | Check-in sa hotel | Sat, Dec 26, 2 PM | |
| gym 06:30 | Gym | Fri, Dec 25, 6:30 AM | |
| gym 6:30 | Gym | Thu, Dec 24, 6:30 PM | |
| in 45 mins call Ana | Call Ana | Thu, Dec 24, 3 PM | |
| tomorrow | Reminder | asks for Fri, Dec 25 | |
| Friday 5pm - send invoice | Send invoice | Fri, Dec 25, 5 PM | |
| lunch (tomorrow 12pm) with team | Lunch with team | Fri, Dec 25, 12 PM | |
| bakasyon dec 28 to jan 2 6am | Bakasyon dec 28 to jan 2 | Mon, Dec 28, 6 AM | |
| 3pm call, bring laptop | Call, bring laptop | Thu, Dec 24, 3 PM | |
| meeting with Mar tuesday 9am | Meeting with Mar | Tue, Dec 29, 9 AM | |
| march in the parade dec 30 7am | March in the parade | Wed, Dec 30, 7 AM | |
| Q1 report jan 4 10am | Q1 report | Mon, Jan 4, 2027, 10 AM | |
| finish chapter 3 by 5pm | Finish chapter 3 | Thu, Dec 24, 5 PM | |
| see you later alligator 4pm | See you later alligator | Thu, Dec 24, 4 PM | |
| do it later | Do it | asks for Thu, Dec 24 | |
| kain tayo sa Linggo ng 12pm | Kain tayo | Sun, Dec 27, 12 PM | |
| meeting ng alas-nuwebe ng umaga sa Martes | Meeting | Tue, Dec 29, 9 AM | |
| bayad sa Meralco tuwing ika-15 9am | Bayad sa Meralco | Fri, Jan 15, 2027, 9 AM | Every 15th |
| pasa DTR bago mag 5pm | Pasa DTR | Thu, Dec 24, 5 PM | |
| pasa DTR bukas bago mag-5pm | Pasa DTR | Fri, Dec 25, 5 PM | |
| time in 8am weekdays | Time in | Fri, Dec 25, 8 AM | Weekdays |
| interview in 4 pm | Interview | Thu, Dec 24, 4 PM | |
| log in 8pm | Log in | Thu, Dec 24, 8 PM | |
| laba every weekend 9am | Laba | Sat, Dec 26, 9 AM | Every Sat |
| netflix every 15 ng buwan 9am | Netflix | Fri, Jan 15, 2027, 9 AM | Every 15th |
| party sabado 3pm onwards | Party | Sat, Dec 26, 3 PM | |
| call 10 or 11am bukas | Call 10 or 11am | Fri, Dec 25, 10 AM | |
| call at 10 or 11 bukas | Call at 10 or 11 | asks for Fri, Dec 25 | |
| follow up HR sa martes next week 2pm | Follow up HR | Tue, Dec 29, 2 PM | |
| follow up HR next week friday 2pm | Follow up HR | Fri, Jan 1, 2027, 2 PM | |
| bukas na ang deadline 5pm | Deadline | Fri, Dec 25, 5 PM | |
| bukas na lang yung laba 9am | Yung laba | Fri, Dec 25, 9 AM | |
| submit forms on or before dec 29 5pm | Submit forms | Tue, Dec 29, 5 PM | |
| be there by 8 sharp | Be there | Fri, Dec 25, 8 AM | |
| charge phone every night 10 | Charge phone | Thu, Dec 24, 10 PM | Every day |
| clearance sa registrar bukas 8:00-12:00 | Clearance sa registrar 8:00-12:00 | Fri, Dec 25, 8 AM | |
| prep for monday meeting sunday 8pm | Prep for monday meeting | Sun, Dec 27, 8 PM | |
| prep for bukas meeting mamaya 8pm | Prep for bukas meeting | Thu, Dec 24, 8 PM | |
| kick-off jan 15 friday 9am | Kick-off | Fri, Jan 15, 2027, 9 AM | |
| kick-off bukas friday 9am | Kick-off | Fri, Dec 25, 9 AM | |

## Small mistakes

One letter that is wrong, missing or too many doesn't matter in the longer names of days and months. Names and words that only look like a day stay as they are.

| You type | Name | When | Repeats |
|---|---|---|---|
| report wensday 3pm | Report | Wed, Dec 30, 3 PM | |
| report wednsday 3pm | Report | Wed, Dec 30, 3 PM | |
| report thrusday 3pm | Report | Thu, Dec 24, 3 PM | |
| report firday 3pm | Report | Fri, Dec 25, 3 PM | |
| report every tusday 9am | Report | Tue, Dec 29, 9 AM | Every Tue |
| report satuday 3pm | Report | Sat, Dec 26, 3 PM | |
| report febuary 3 9am | Report | Wed, Feb 3, 2027, 9 AM | |
| report 5 janaury 9am | Report | Tue, Jan 5, 2027, 9 AM | |
| report tomorow 3pm | Report | Fri, Dec 25, 3 PM | |
| report tmorrow 3pm | Report | Fri, Dec 25, 3 PM | |
| call Frida 3pm | Call Frida | Thu, Dec 24, 3 PM | |
| call Sundar 3pm | Call Sundar | Thu, Dec 24, 3 PM | |
| sundae with Mondal 3pm | Sundae with Mondal | Thu, Dec 24, 3 PM | |
| buy sundry items 3pm | Buy sundry items | Thu, Dec 24, 3 PM | |
| report 330pm | Report | Thu, Dec 24, 3:30 PM | |
| report 1030 am | Report | Fri, Dec 25, 10:30 AM | |
| report 0:30am | Report | Fri, Dec 25, 12:30 AM | |
| order 300 pcs 3pm | Order 300 pcs | Thu, Dec 24, 3 PM | |

## Days and times that don't exist

TaDock says so, and nothing is saved until it's right.

| You type | Name | When | Repeats |
|---|---|---|---|
| report feb 30 3pm | Report | there's no Feb 30 | |
| report 31 june | Report | there's no Jun 31 | |
| report 31st of september 9am | Report | there's no Sep 31 | |
| report dec 32 3pm | Report | there's no Dec 32 | |
| report dec 0 3pm | Report | there's no Dec 0 | |
| report feb 29 2027 9am | Report | there's no Feb 29, 2027 | |
| report 2027-02-29 9am | Report | there's no Feb 29, 2027 | |
| report every 32nd 9am | Report | there's no 32nd | |
| report 25:00 | Report 25:00 | there's no 25:00 | |
| report bukas 24:00 | Report 24:00 | there's no 24:00 | |
| report 3:75pm | Report 3:75pm | there's no 3:75pm | |
| report 3:3pm | Report 3:3pm | there's no 3:3pm | |
| report 99pm | Report 99pm | there's no 99pm | |
| report feb 29 9am | Report | Tue, Feb 29, 2028, 9 AM | |
| may 50 tao sa event bukas 9am | May 50 tao sa event | Fri, Dec 25, 9 AM | |
| meeting with Mar 45 min bukas 9am | Meeting with Mar 45 min | Fri, Dec 25, 9 AM | |
| read Isaiah 40:31 8pm | Read Isaiah 40:31 | Thu, Dec 24, 8 PM | |
| prize for the 100th customer bukas 9am | Prize for the 100th customer | Fri, Dec 25, 9 AM | |
| invoice 2026-13-05 bukas 9am | Invoice 2026-13-05 | Fri, Dec 25, 9 AM | |

## Too much for one reminder

TaDock can't do these yet, so it keeps everything you typed and asks, instead of guessing.

| You type | Name | When | Repeats |
|---|---|---|---|
| drink water every 2 hours 9am | Drink water every 2 hours 9am | asks | |
| water plants every other day 7am | Water plants every other day 7am | asks | |
| take meds 8am and 8pm | Take meds 8am and 8pm | asks | |
| order food 30 mins before 6pm | Order food 30 mins before 6pm | asks | |
| gym every mon and wed 6am | Gym every mon and wed 6am | asks | |
| klase tuwing martes at huwebes 1pm | Klase tuwing martes at huwebes 1pm | asks | |
| klase MWF 9am | Klase MWF 9am | asks | |
| shift tuesday to saturday 8am | Shift tuesday to saturday 8am | asks | |
| sweldo every 15 and 30 9am | Sweldo every 15 and 30 9am | asks | |
| mass every first friday 6pm | Mass every first friday 6pm | asks | |
| report every 3rd friday 9am | Report every 3rd friday 9am | asks | |
| send invoice first monday of january | Send invoice first monday of january | asks | |
| vitamins every day except sunday 9am | Vitamins every day except sunday 9am | asks | |
