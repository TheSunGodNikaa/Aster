# ASTER Help

## Getting started

### Sign in and choose a year
![Financial year and working date](screens/start.png)
Start here on a new installation or when changing the year you work in.

1. Create the first administrator on first use. Sign in to open your workspace.
2. Select the financial year containing the transaction date. For example, **5 March 2027** belongs to **2026–27**, which starts on 1 April 2026.
3. Pick the working date on the calendar and check both the day and year. Choose **Open workspace**.
4. New accounts open **Workspace setup**. Enter your registration details, licence, contact information and address. Choose an invoice prefix. Either enter all bank fields or leave all four blank.
5. Preview preferences. Use **Edit** on Review to correct details, then select **Save workspace**. Return to the same year after closing ASTER to resume unfinished setup.
6. Choose **Dashboard** to add suppliers, customers and products. Post a purchase before trying to sell the stock.

Existing accounts go straight to the workspace. Use **Company settings** to edit business details. New accounts with complete company details only need to confirm preferences.

**Add a user** Select **Create account** on the sign-in screen. The first administrator approves with their own password. Within five minutes, enter a new username and a password of at least 10 characters, confirm it and create the account. Each additional user starts with separate records and cannot approve accounts. After upgrading, previously shared records stay with the first administrator. For file privacy outside ASTER, use separate Windows accounts.

**Practice separately** Start ASTER with the --test-shop option. Check that the window title starts with [TEST SHOP] before entering sample transactions. Create a financial year and first administrator there. Practice data stays in a separate folder between runs. Launch normally to return to your shop.

**Too many attempts?** Five consecutive incorrect passwords temporarily lock the account for 60 seconds. Wait for the time shown before trying again. Restarting ASTER does not shorten the wait. Incorrect current passwords during password changes count toward the same limit.

**Wrong date?** Check the date on each form before posting. The working date and the computer's calendar date can differ. A date outside the selected year requires a different financial year.

### Find your way around
![Overview and workspace navigation](screens/dashboard.png)
The sidebar opens modules. The tabs along the top let you switch between open pages.

1. Use **Overview** to check sales, purchases and outstanding amounts. Check the selected period before comparing numbers.
2. Open the bell for notifications. Use the three dots beside it to open **Help** from any workspace page.
3. Search Help by task, for example **partial payment**, **missing stock** or **cash out**. Select a screenshot to enlarge it.
4. Press **Esc** to leave the enlarged view or close Help. Your place in the workspace is preserved.

**Why do totals differ?** A sale increases sales on its invoice date. A later receipt moves money on the payment date. A credit note reduces sales on the return date.

### Start a new financial year
![Year selector and calendar](screens/start.png)
Create the next year after reviewing the closing figures for the existing year.

1. Review stock, outstanding balances and cash. Create a backup and keep it outside the application folder.
2. At the year selector, choose **+ Add next financial year**. Check the years carefully before proceeding.
3. Select the new year and a date within it. Open the workspace and compare opening balances and stock against the prior closing figures.

**Take care.** Once a newer year exists, ASTER protects historical settlements, returns and adjustments. To view an older year, select it from the list. **Delete year** removes a year and is not a way to switch years.

### Notifications and shortcuts
![Bell, Help menu and workspace tabs](screens/dashboard.png)
Use the bell in the upper right to review activity.

1. Open a notification to inspect its related page where available. Choose **Mark all read** after reviewing outstanding items.
2. Use **F1** to open the guide for your current workspace. **Ctrl+F** focuses Help search. On a narrow window use the menu icon to browse all topics.
3. Select a screenshot to enlarge it. Choose **Actual size** and scroll to inspect small controls. Use the back arrow to return to the instructions.

**Looking for a payment?** Check the selected party's receipt or payment history for the transaction itself. Notification read status has no effect on balances.

## Setup and masters

### Company settings
![Company details and invoice settings](screens/company.png)
Open **Masters → Company settings** before issuing the first invoice.

1. Enter the business name, address and contact details as they should appear on documents.
2. Check the state and GST registration details together. Review the invoice prefix.
3. Choose **Save changes**. Reopen the page and check the saved details.

**Check first.** Posted documents preserve saved information. Changing a master record does not rewrite previous invoices.

### Customers
![Customer directory and editor](screens/customers.png)
Open **Masters → Customers** for people or businesses that buy from you.

1. Search by name, phone, city or GSTIN to avoid duplicates.
2. Choose **New customer** or select an existing record. Check the address, state and contact details.
3. Enter an opening balance only for debt brought into this year. Do not include invoices already entered in ASTER.
4. Choose **Save customer** or **Save changes**. Find the customer in **Accounts → Customers** to check the balance.

**Missing from a sale?** Check that the customer is active and that you opened the right financial year.

### Suppliers
![Supplier directory and trading details](screens/suppliers.png)
Open **Masters → Suppliers** for businesses you purchase from.

1. Search the directory. Choose **New supplier** if the business is missing.
2. Enter its legal name, state, GSTIN where applicable and contact details. Review any opening amount you owe.
3. Check the manufacturers and products supplied, then choose **Save supplier**.

**Making a payment?** Use **Payments & ledger → Suppliers**. Editing an opening balance to reflect a payment loses the link to the bill.

### Products and medicines
![Product catalogue and filters](screens/products.png)
Open **Masters → Products and medicines** to maintain the catalogue.

1. Search for the product and check the pack or unit before creating another record.
2. Choose **New product**. Set its name, manufacturer, unit, HSN, GST rate and stock handling as applicable.
3. Save the product. Use **Purchase** to receive a batch with its actual quantity, expiry and rates.

**Product exists but stock is zero?** A catalogue record alone adds no inventory. Check **Stock → Movements** for the posted purchase.

## Buying and selling

### Receive a purchase
![Purchase entry and supplier bill fields](screens/purchase.png)
Open **Transactions → Purchase** with the supplier bill in front of you.

1. Select the supplier. Enter the supplier invoice number and invoice date.
2. Add each product, batch, expiry, paid quantity, free quantity and rates. Keep free units separate from billed units.
3. Check discounts, taxable value, GST and total against the bill. Use **Ctrl+N** for another line.
4. Choose **Post purchase & update stock**. Verify the batch in **Stock** and the bill in **Accounts → Suppliers**.

**Duplicate bill?** Check the supplier and invoice number in the purchase report before trying again.

### Return goods to a supplier
![Purchase return with an original bill selected](screens/purchase-return.png)
Use **Transactions → Purchase returns** when goods go back to a supplier.

1. Choose **New return**. Find the original purchase by supplier or bill number and select it.
2. Enter the date and reason. Match the batch. Enter only the quantities going back, leaving untouched lines blank.
3. Check the remaining original quantity and current stock. Both must cover the return.
4. Choose **Review return**, check the tax and supplier credit, then **Confirm and post return**.
5. Open **Return history → View document** to check the numbered return.

**Example.** Returning two of ten paid packs reduces stock by two and reduces the payable. A paid bill can leave a supplier credit. No cash refund is recorded.

### Create a sales invoice
![Sales invoice and customer selection](screens/sales.png)
Open **Transactions → Sales invoice** when dispatching goods.

1. Select the customer and check the invoice date and state.
2. Search for each product. Check the quantities, available stock, rates and discounts. Repeated selection can increase a quantity.
3. Review GST, round-off and the final amount. Enter only money actually collected and check the payment method.
4. Choose **Post invoice** once. Look in **Invoices** for the posted number and remaining balance.

**PDF failed?** If the invoice was saved, choose **Retry document export** or **Export later** to continue billing. Posting the sale again would deduct stock twice. To recover the PDF after restarting, open **Invoices > View invoice > Create PDF**.

### Sales returns and credit notes
![Sales return with a customer invoice selected](screens/sales-return.png)
Open **Transactions → Sales returns** for a customer returning goods from a posted invoice.

1. Search by customer or invoice number. Select the source invoice and match each batch.
2. Enter the return date, reason and paid or free quantities returned. Choose **Review return**.
3. Check GST, invoice rounding and customer credit. This workflow puts goods back into available stock. Use it only for units cleared for resale.
4. Confirm the resale check and choose **Issue credit note**. Open **Credit notes → View document** to verify it.

**Already paid?** The credit stays on the customer account. A cash refund, quarantine and a return against a prior financial year are separate workflows that this screen does not provide.

### Correct a posted return
![Original sale and return quantities](screens/sales-return.png)
Use a reversal when the return itself was entered incorrectly.

1. Open **Sales returns → Credit notes** or **Purchase returns → Return history**. Check **View document** against the original invoice.
2. Choose **Reverse return**, check the date and explain the error. Choose **Confirm reversal** only once.
3. Verify stock movements and the party ledger before posting a corrected return.

**Blocked reversal?** Reverse newer credit notes on the same invoice first, or newer purchase returns on the affected lines. A sales reversal also needs sufficient stock. A year already carried forward is protected.

### Invoices and payments
![Invoice register, filters and balances](screens/invoices.png)
Open **Transactions → Invoices** to look up a sale or collect money against one bill.

1. Choose the period and customer. Search by invoice number. Clear filters if a bill appears missing.
2. Use **View invoice** to inspect the document. The register shows the net amount after credits.
3. Choose **Record receipt**. Payments & ledger opens with only that invoice selected. Enter the amount received or choose **Full**. Check the date, method and reference, then choose **Post receipt**.
4. Return to **Invoices** and choose **History** to check the receipt. Verify the remaining amount due. Use **Payments & ledger → Customers** for a receipt covering several bills.

**Avoid double entry.** Money entered while posting the sale is already recorded. Only enter the additional collection.

### View or print an invoice
![Invoice register and View invoice action](screens/invoices.png)
Use the posted document when a customer needs another copy.

1. In **Invoices**, find the correct invoice number and check the customer and date.
2. Choose **View invoice**. Check the preview and page count, then use the print control to select the printer and pages.
3. If the PDF is missing, choose **Create PDF**. ASTER creates the PDF from the saved sale. If Excel cannot export it, ASTER renders the invoice template directly. You only need a printer for paper copies. Your stock, balances and any existing workbook stay unchanged. Once the export finishes, choose **View invoice** again.

**Check the original number.** A credit note changes the outstanding amount but the original invoice file still shows the original sale.

## Inventory

### Check stock and expiry
![Stock overview with batch information](screens/stock.png)
Open **Transactions → Stock → Overview** to see what is on hand.

1. Search by product or batch. Clear any previous filter before comparing totals.
2. Select the product and check the batch number, expiry and quantities. Review paid and free stock separately.
3. Use the low-stock, expiring, expired or out-of-stock filters to narrow the list.

**Unexpected quantity?** Trace its movements before making a correction. A missed purchase and a counting error need different actions.

### Trace a stock movement
![Movement register and reconciliation](screens/movements.png)
Open **Stock → Movements** to answer why a batch changed.

1. Search by product, batch, document or reason. Choose the movement type and date range, then **Apply filters**.
2. Select **View** to inspect the movement. Use **Filter this batch** to isolate the batch.
3. Match increases and decreases to purchases, sales, returns, adjustments and reversals.

**Reconciliation** compares stored quantities with the sum of movements. Use **Review discrepancies** if available. A matching ledger cannot confirm a physical count by itself.

### Adjust a physical count
![Stock adjustment form and batch search](screens/adjustments.png)
Use **Stock → Adjustments** for damage, expiry, missing stock or a verified count correction.

1. Find and select the batch. Check its current paid and free quantities.
2. Choose **Remove stock** or **Add stock**. Set the date and reason. Enter positive quantities and an explanatory note.
3. Choose **Review adjustment**. Compare the predicted balance with the physical count. Choose **Confirm and post adjustment**.
4. For an error, open the adjustment register, select **View → Reverse adjustment**, supply the reason and confirm.

**Example.** If ASTER shows 12 units and you count 10, remove **2**. Entering 10 would leave only 2. Adjustments do not create a supplier or customer credit.

## Accounts and cash

### Review an account
![Account overview and document history](screens/accounts.png)
Open **Accounts** to check balances, credit limits, charts and documents.

1. Choose **Customers** or **Suppliers** and find the party by name.
2. Select the account to review its profile and outstanding documents.
3. Choose **Open payments & ledger** to work with that party directly. The Accounts tab keeps your place.

### Record a customer receipt
![Customer receipt and invoice allocation](screens/customers-ledger.png)
Open **Payments & ledger → Customers** when a customer pays you.

1. Select the customer and check outstanding invoices and opening debt. Choose **Record receipt**.
2. Enter the receipt date, payment method, reference and notes. Allocate the amount to the appropriate invoices or opening balance.
3. Check that the allocation total equals the money received. Choose **Post receipt**.
4. Select the receipt in **Receipts** to review its allocations. For an eligible incorrect receipt, choose **Reverse**, enter a reason and confirm. Receipts marked **Invoice** are read-only here.

**Example.** A ₹1,500 receipt split as ₹1,000 and ₹500 across two bills appears once in Day book. Do not enter another cash voucher.

### Pay a supplier
![Supplier payment and purchase allocation](screens/suppliers-ledger.png)
Open **Payments & ledger → Suppliers** when paying a supplier.

1. Select the supplier and check the net amount payable. Choose **Pay supplier**.
2. Enter payment date, method, reference and notes. Allocate the payment to one or more purchases or the unpaid opening balance.
3. Check the total and choose **Post payment**. Select the row in **Payments** to verify the allocations. The purchase documents in **Accounts** show **Paid** and **Due**.
4. To correct an eligible payment, choose **Reverse**, enter a reason and confirm. Check the ledger before re-entering it.

**Partial payment.** Paying ₹600 against a ₹1,000 unpaid bill leaves ₹400 due. Credits can reduce the total you are allowed to pay.

### Review or reverse a payment
![Payment history with a selected supplier payment and its allocation](screens/payment-history.png)
Open **Payments & ledger** and select a party. Choose **Receipts** for customers or **Payments** for suppliers.

1. Select the row and check the date, amount, method and allocations. A receipt marked **Invoice** can be inspected here but cannot be reversed here.
2. To correct an eligible entry, choose **Reverse**. Check the date shown. ASTER uses the working date for the reversal.
3. Enter the reason and choose **Confirm reversal**. The original row remains visible with its reversal date. Verify the restored balance on **Ledger** before posting a replacement.

### Read a transaction ledger
![Customer ledger with a running balance](screens/transaction-ledger.png)
Open **Payments & ledger** to follow one party's balance through the selected financial year.

1. Choose **Customers** or **Suppliers**. Search by name, city, phone or GSTIN and select the party. Press Enter in the search field to select the first match.
2. Choose **Ledger** to follow the opening balance, invoices, payments, returns and reversals in date order. A positive balance is money to collect from a customer or pay to a supplier.
3. Switch back to **Receipts** or **Payments** to inspect individual settlements. Press **F5** to refresh after completing or cancelling an entry.

**Example** A customer owes ₹2,000 and pays ₹750. The receipt appears as a credit and the running balance drops to ₹1,250. A supplier payment reduces the balance through a debit.

### Read the day book
![Day book with sales, receipts and payments](screens/day.png)
Open **Accounts & Reports → Day & cash book → Day book** to review everything recorded for one business date.

1. Use the arrows or calendar to select the date. **Working day** returns to the date chosen at sign-in.
2. Read **Value** as the document amount. **In** and **Out** show actual payments across all methods. A credit sale can have a value without any money received.
3. Press **Ctrl+F** to find a party, reference or document. Select a row for details. Use **↑ / ↓** to move, **Enter** to toggle details and **F5** to refresh.

**Why are there two rows?** A sale and its receipt are different events. Search narrows the register while the summary still covers the whole day.

### Balance the cash book
![Cash book with a running cash balance](screens/cash.png)
Open **Day & cash book → Cash book** to reconcile physical cash. UPI, bank transfers and cheques stay outside this balance.

1. If the balance says **Unset**, use **Set opening cash**. Enter the amount held at the start of the financial year, even if you are viewing a later day. Check carefully because it can be set only once.
2. Compare **Opening + Cash in − Cash out** with **Closing**. Check the running balance beside each movement.
3. Use **Other cash entry** only for other cash movements such as delivery charges. Choose the direction, enter the amount and reason, then **Review → Confirm entry**.
4. Select an incorrect manual voucher and choose **Reverse entry**. Correct customer and supplier payments at their original source.

**Example.** Opening ₹2,000 plus ₹500 received less ₹125 spent leaves ₹2,375. A ₹1,000 UPI payment does not change that figure. The closing balance carries forward when the next financial year is created.

### Trace a change in the audit log
![Audit log with a cash voucher selected](screens/audit.png)
Open **Accounts & reports → Audit log**. Press **F1** on the audit screen to return to this guide.

1. Choose the financial year containing the transaction. Search by document number, party name or reason. Select a module and action to narrow the list.
2. Set **From date** and **To date** to filter by transaction date, including both endpoints. A reversal uses its reversal date. **Recorded locally** shows when ASTER saved the change on the computer.
3. Select a row to read its recorded values or compare **Before** and **After**. Use the arrow keys to move between rows. On smaller screens, press **Enter** to open details.
4. Choose **View source record** for the current document summary. Use **Older** and **Newer** to change pages, **Reset** to clear filters and **F5** to refresh.

**Example** Search for a supplier payment such as SP-1. If it was reversed, compare the original posting with the reversal reason. A receipt can also appear as an edit to the invoice balance. Count the payment only once.

**Coverage** History begins with the audit upgrade and tracks document summaries. Individual line edits are outside its scope. Administrator is the fallback label when the document has no recorded user. Restoring a backup returns the log to the state saved in that backup. For sign-ins, open Settings → Account activity.

### Reports and CSV export
![Report filters and export controls](screens/reports.png)
Open **Accounts & Reports → Reports** to review a period or export data.

1. Select sales, purchases, stock, receivables, payments or GST. Set the required date range where available.
2. Review totals and search the rows. Check the date range and filters before comparing with another page.
3. Choose **Export CSV**. Note the file location in the confirmation and open the exported file to verify it.

**Stock quantity and value.** Quantity includes free units. Stock value uses only purchased units at their purchase rate. A batch with only free units has a value of zero.

**Customer payments.** Gross receipts include all incoming customer payments. Net collected deducts reversals on the dates they occurred, so it can be negative for a day. The dashboard groups gross receipts by payment mode.

**Comparing months.** A return reduces sales or purchases on the return date. A reversal appears on its own date. An original invoice can therefore fall outside the selected period.

## System and recovery

### About ASTER and updates
![About ASTER showing the version and database details](screens/about.png)
Open the **three-dot menu** beside notifications and choose **About ASTER**. The version appears beside the logo. The financial year in this example is sample data.

- Choose **Copy system details** to share build and database versions with support. Customer records and file paths stay private.
- Open **Licences** and search by component name or licence. Select a result to read the available notices.
- ASTER checks public GitHub releases in the background when the workspace first opens. Offline billing still works. Use **Check for updates** to retry or select the download icon beside your profile.
- Review the version and release notes, then choose **Download**. You can cancel during transfer. ASTER checks the file size and SHA-256 digest before offering installation.
- Save drafts, finish invoice exports and back up your data. Select **Install update** and confirm **Close ASTER and run installer**. Reopen ASTER after Windows Installer finishes.
- If no release is available or verification fails, keep using the current version. Never run a partial download.

### Backup and restore
![System settings and database maintenance](screens/settings.png)
Open **System → Settings → Backup & restore** before maintenance or moving data.

Back up each workspace separately. Each archive contains the current workspace and its registered financial years. Save exported invoices and preferences separately. The administrator backup also contains the sign-in accounts and their workspace links. Restoring an older administrator backup can remove access to users created later. Keep a current administrator backup and restore user archives from the matching account.

1. Choose **Create backup**, select a destination and wait for the success message. Keep a separate copy of the **.asterbackup** file.
2. Save all drafts and wait for invoice exports to finish. Make a fresh backup. Only one copy of ASTER can open the same data folder at a time.
3. Choose **Restore backup** only when ready to replace the active data. Selecting the archive starts the restore. Check the filename and date before accepting the file picker.
4. Restore ends the session. Choose **Copy backup path** and save that location, then choose **Close ASTER**. Reopen ASTER and sign in with the credentials from the restored backup.
5. Verify the financial year, latest invoices, stock and party balances before resuming billing.

**Interrupted restore.** Reopen ASTER. If the replacement was incomplete, ASTER attempts to restore the previous databases before opening them. If recovery is blocked, keep the safety archive and the data folder intact, including the recovery files. Save the error message for support.

**If a check fails**, keep the error message and the original archive. Use **Run database check** to check the selected year. Avoid posting further entries until the cause is clear.

### Profile and preferences
![User preferences and profile controls](screens/preferences.png)
Open your profile in the workspace header and choose **User preferences**.

1. Review your profile details. Use **Save changes** for edited information.
2. To change your password, enter the current password, the new password and confirmation. Choose **Update password**.
3. Open **Settings** for application preferences. Try reduced motion if transitions are distracting or compact density if you need more rows on screen.
4. In **Settings**, scroll to **Account activity** and choose **Load activity** to see up to 50 recent events in local time, newest first. Choose it again to refresh. If you see a sign-in you do not recognise, change your password.

**Shared computer?** Sign out after work and keep your password private.
