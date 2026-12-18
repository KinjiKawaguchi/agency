import Testing

@testable import AgencyModel

@Suite("The org screen's stack of the tree, a member and a unit")
struct UnitsStackTests {
    private func phone(member: Bool, unit: Bool, leftForTasks: Bool = false) -> UnitsStack {
        UnitsStack(isSplit: false, hasMember: member, hasUnit: unit, isLeftForTasks: leftForTasks)
    }

    @Test("tree, member, task: the task's page is over the member's, which stays under it, so that back uncovers the member and another back the tree")
    func memberThenTask() {
        let tree = phone(member: false, unit: false)
        #expect(!tree.pushesMember && !tree.pushesUnitOverMember && !tree.pushesUnitOverTree)
        let member = phone(member: true, unit: false)
        #expect(member.pushesMember && !member.pushesUnitOverMember && !member.pushesUnitOverTree)
        let task = phone(member: true, unit: true, leftForTasks: true)
        #expect(task.pushesMember && task.pushesUnitOverMember && !task.pushesUnitOverTree, "the member's page is not taken away")
        #expect(phone(member: true, unit: false) == member, "back from the task is the member's page as it was")
        #expect(phone(member: false, unit: false) == tree)
    }

    @Test("a unit opened from a member's page is pushed over it; a unit chosen in the tree has no member under it")
    func unitOverMember() {
        let overMember = phone(member: true, unit: true)
        #expect(overMember.pushesUnitOverMember && !overMember.pushesUnitOverTree)
        let overTree = phone(member: false, unit: true)
        #expect(overTree.pushesUnitOverTree && !overTree.pushesUnitOverMember && !overTree.pushesMember)
    }

    @Test("beside the tree nothing is pushed: the member gives its place to the unit that is chosen and to the task it was left for")
    func split() {
        let member = UnitsStack(isSplit: true, hasMember: true, hasUnit: false, isLeftForTasks: false)
        #expect(member.showsMember && !member.pushesMember)
        for (unit, left) in [(true, false), (true, true), (false, true)] {
            let other = UnitsStack(isSplit: true, hasMember: true, hasUnit: unit, isLeftForTasks: left)
            #expect(!other.showsMember && !other.pushesMember && !other.pushesUnitOverMember && !other.pushesUnitOverTree)
        }
    }
}
